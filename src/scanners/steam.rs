use crate::model::{Achievement, AchievementSummary, Game, GameInfo, GameSource, Lang, SteamConfig};
use crate::storage;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

#[derive(Debug, Clone)]
pub enum VdfNode {
    Map(Vec<(String, VdfNode)>),
    Str(String),
}

impl VdfNode {
    pub fn as_map(&self) -> Option<&[(String, VdfNode)]> {
        match self {
            VdfNode::Map(m) => Some(m),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&VdfNode> {
        self.as_map()?
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            VdfNode::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

pub fn parse_vdf(input: &str) -> VdfNode {
    fn lex(input: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let chars: Vec<char> = input.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            if c == '{' || c == '}' {
                tokens.push(c.to_string());
                i += 1;
                continue;
            }
            if c == '"' {
                i += 1;
                let mut s = String::new();
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        match chars[i] {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            '\\' => s.push('\\'),
                            '"' => s.push('"'),
                            other => s.push(other),
                        }
                    } else {
                        s.push(chars[i]);
                    }
                    i += 1;
                }
                i += 1;
                tokens.push(s);
                continue;
            }
            let mut s = String::new();
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '{' && chars[i] != '}' {
                s.push(chars[i]);
                i += 1;
            }
            tokens.push(s);
        }
        tokens
    }

    fn parse_map(tokens: &[String], pos: &mut usize) -> Vec<(String, VdfNode)> {
        let mut entries = Vec::new();
        while *pos < tokens.len() {
            let tok = &tokens[*pos];
            if tok == "}" {
                *pos += 1;
                break;
            }
            let key = tok.clone();
            *pos += 1;
            if *pos >= tokens.len() {
                break;
            }
            if tokens[*pos] == "{" {
                *pos += 1;
                let sub = parse_map(tokens, pos);
                entries.push((key, VdfNode::Map(sub)));
            } else {
                let val = tokens[*pos].clone();
                *pos += 1;
                entries.push((key, VdfNode::Str(val)));
            }
        }
        entries
    }

    let tokens = lex(input);
    let mut pos = 0;
    VdfNode::Map(parse_map(&tokens, &mut pos))
}

pub fn resolve_steam_path(cfg: &SteamConfig) -> Option<PathBuf> {
    if !cfg.path.trim().is_empty() {
        let p = PathBuf::from(cfg.path.trim());
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Software\\Valve\\Steam",winreg::enums::KEY_QUERY_VALUE) {
        if let Ok(p) = hkcu.get_value::<String, _>("SteamPath") {
            let pb = PathBuf::from(p.replace('/', "\\"));
            if pb.exists() {
                return Some(pb);
            }
        }
    }
    let default = PathBuf::from(r"C:\Program Files (x86)\Steam");
    if default.exists() {
        Some(default)
    } else {
        None
    }
}

pub fn steam_library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(raw) = fs::read_to_string(vdf_path) {
        let tree = parse_vdf(&raw);
        if let Some(root) = tree.get("libraryfolders").and_then(|n| n.as_map()) {
            for (_, val) in root {
                if let Some(p) = val.get_str("path") {
                    let pb = PathBuf::from(p.replace("\\\\", "\\"));
                    if pb.exists() && !libs.iter().any(|x| x.eq_ignore_ascii_case(&pb)) {
                        libs.push(pb);
                    }
                }
            }
        }
    }
    libs
}

fn is_steam_tool(appid: &str, name: &str) -> bool {
    if appid == "228980" {
        return true; // Steamworks Common Redistributables
    }
    let lower = name.to_ascii_lowercase();
    lower.contains("steamworks common")
        || lower.contains("proton ")
        || lower.contains("steam linux runtime")
        || lower.ends_with(" dedicated server")
        || lower.ends_with(" soundtrack")
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}

impl PathEqIgnoreCase for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

fn recent_account(root:&Path)->Option<String>{
    let raw=fs::read_to_string(root.join("config/loginusers.vdf")).ok()?;
    let tree=parse_vdf(&raw);
    let users=tree.get("users")?.as_map()?;
    let mut recent=users.iter().filter(|(id,user)|id.len()==17 && id.parse::<u64>().is_ok_and(|v|v>76561197960265728) && user.get_str("MostRecent")==Some("1"));
    let id=recent.next()?.0.clone();
    recent.next().is_none().then_some(id)
}

pub fn active_steam_user_id(steam_root: &Path) -> Option<String> {
    if let Some(id)=recent_account(steam_root){
        return Some((id.parse::<u64>().ok()?-76561197960265728).to_string())
    }
    // With no active account, only a single unambiguous local profile is usable.
    let mut ids=fs::read_dir(steam_root.join("userdata")).ok()?.flatten().filter_map(|e|{
        let name=e.file_name().into_string().ok()?;
        (crate::downloads::valid_id(&name) && e.path().join("config/localconfig.vdf").is_file()).then_some(name)
    });
    let uid=ids.next()?;
    ids.next().is_none().then_some(uid)
}

pub(super) fn snapshot_account(name:&str)->Option<u64>{
    if name=="owned-local.json"{return Some(0)}
    let id=name.strip_prefix("owned-")?.strip_suffix(".json")?.parse::<u64>().ok()?;
    (id>76561197960265728 && id<=76561197960265728+u32::MAX as u64).then_some(id)
}

fn read_localconfig_stats(steam_root: &Path, user_id: &str) -> HashMap<String, (u64, u64)> {
    let mut map = HashMap::new();
    let path = steam_root
        .join("userdata")
        .join(user_id)
        .join("config")
        .join("localconfig.vdf");
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    let tree = parse_vdf(&raw);
    let apps = tree
        .get("UserLocalConfigStore")
        .and_then(|n| n.get("Software"))
        .and_then(|n| n.get("Valve"))
        .and_then(|n| n.get("Steam"))
        .and_then(|n| n.get("apps"))
        .and_then(|n| n.as_map());
    if let Some(apps) = apps {
        for (appid, node) in apps {
            let playtime = node
                .get_str("Playtime")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let last_played = node
                .get_str("LastPlayed")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if playtime > 0 || last_played > 0 {
                map.insert(appid.clone(), (playtime, last_played));
            }
        }
    }
    map
}

pub fn find_steam_cover(steam_root: &Path, appid: &str) -> Option<String> {
    let art_2x = storage::data_dir()
        .join("steam-art")
        .join(format!("{appid}_2x.jpg"));
    if art_2x.exists() {
        return Some(art_2x.to_string_lossy().to_string());
    }

    let dir = steam_root.join("appcache").join("librarycache").join(appid);
    let direct_candidates = [
        dir.join("library_600x900_2x.jpg"),
        dir.join("library_capsule_2x.jpg"),
        dir.join("library_600x900.jpg"),
        dir.join("library_capsule.jpg"),
    ];
    for c in &direct_candidates {
        if c.exists() {
            return Some(c.to_string_lossy().to_string());
        }
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let sub = entry.path();
            if sub.is_dir() {
                for name in [
                    "library_600x900_2x.jpg",
                    "library_capsule_2x.jpg",
                    "library_600x900.jpg",
                    "library_capsule.jpg",
                ] {
                    let p = sub.join(name);
                    if p.exists() {
                        return Some(p.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    let cached = storage::data_dir()
        .join("steam-art")
        .join(format!("{appid}_cover.jpg"));
    if cached.exists() {
        return Some(cached.to_string_lossy().to_string());
    }
    None
}

pub fn find_steam_hero(steam_root: &Path, appid: &str) -> Option<String> {
    let dir = steam_root.join("appcache").join("librarycache").join(appid);
    let direct = dir.join("library_hero.jpg");
    if direct.exists() {
        return Some(direct.to_string_lossy().to_string());
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let sub = entry.path();
            if sub.is_dir() {
                let p = sub.join("library_hero.jpg");
                if p.exists() {
                    return Some(p.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SteamInfoEntry {
    name: Option<String>,
    release: Option<String>,
    year: Option<String>,
    dev: Option<String>,
    #[serde(rename = "pub")]
    pub_name: Option<String>,
    genres: Option<String>,
    overview: Option<String>,
    #[serde(default)]
    shots: Vec<String>,
    #[serde(default)]
    estimated_bytes: Option<u64>,
}

fn load_steam_info_map() -> HashMap<String, SteamInfoEntry> {
    let path = storage::data_dir().join("steam-info.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(map) = serde_json::from_str(&raw) {
            return map;
        }
    }
    HashMap::new()
}

// A depot ID alone need not be a DLC ID. Only trust explicit associations
// on installed, versioned depots. Ownership cannot be inferred from local files.
fn installed_addons(state:&VdfNode,base:&str)->Vec<String>{
    let mut ids=Vec::new();
    if let Some(depots)=state.get("InstalledDepots").and_then(VdfNode::as_map){
        for (depot,entry) in depots{
            if !crate::downloads::valid_id(depot) ||
                !entry.get_str("manifest").and_then(|v|v.parse::<u64>().ok()).is_some_and(|n|n>0){continue}
            if let Some(id)=entry.get_str("dlcappid").filter(|id|*id!=base && crate::downloads::valid_id(id)){
                ids.push(id.to_owned());
            }
        }
    }
    ids.sort();
    ids.dedup();
    ids
}

#[test]
fn explicit_dlc_depots_only(){
    let v=parse_vdf(r#""InstalledDepots" {
        "101" {"manifest" "11" "dlcappid" "42"}
        "102" {"manifest" "12" "DlcAppID" "42"}
        "103" {"manifest" "13"}
        "104" {"manifest" "0" "dlcappid" "43"}
        "105" {"manifest" "14" "dlcappid" "40"}
    } "StagedDepots" {"106" {"manifest" "5" "dlcappid" "44"}}"#);
    assert_eq!(installed_addons(&v,"40"),["42"]);
}

pub fn scan_installed_steam(cfg: &SteamConfig) -> Vec<Game> {
    if !cfg.enabled {
        return Vec::new();
    }
    let Some(steam_root) = resolve_steam_path(cfg) else {
        return Vec::new();
    };
    let stats = active_steam_user_id(&steam_root)
        .map(|uid| read_localconfig_stats(&steam_root, &uid))
        .unwrap_or_default();
    let info_map = load_steam_info_map();

    let mut games = Vec::new();
    let mut seen_ids = HashSet::new();

    for lib in steam_library_folders(&steam_root) {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let tree = parse_vdf(&raw);
            let Some(app_state) = tree.get("AppState") else {
                continue;
            };
            let Some(appid) = app_state.get_str("appid").map(|s| s.trim().to_string()) else {
                continue;
            };
            if !crate::downloads::valid_id(&appid) || path.file_name().and_then(|x|x.to_str())!=Some(format!("appmanifest_{appid}.acf").as_str()){continue}
            let title = app_state
                .get_str("name")
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| format!("Steam {appid}"));
            if cfg.hide_tools && is_steam_tool(&appid, &title) {
                continue;
            }
            let state_flags = app_state
                .get_str("StateFlags")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0);
            if (state_flags & 4) == 0 || (state_flags & 1) != 0 {
                continue;
            }
            let Some(dir_name) = app_state.get_str("installdir").map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            if !valid_install_leaf(dir_name){continue}
            let dir_pb = steamapps.join("common").join(dir_name);
            let dir_has_files = dir_pb.is_dir()
                && fs::read_dir(&dir_pb)
                    .ok()
                    .and_then(|mut it| it.next())
                    .is_some();
            if !dir_has_files {
                continue;
            }
            if !seen_ids.insert(appid.clone()) {
                continue;
            }
            let installdir = Some(dir_pb.to_string_lossy().to_string());
            let size_bytes = app_state
                .get_str("SizeOnDisk")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let (steam_minutes, last_played) = stats.get(&appid).copied().unwrap_or((0, 0));
            let cover_path = find_steam_cover(&steam_root, &appid);
            let hero_path = find_steam_hero(&steam_root, &appid);

            let meta = info_map.get(&appid);
            let info = GameInfo {
                installed_dlc: installed_addons(app_state,&appid),
                overview: meta.and_then(|m| m.overview.clone()),
                release: meta.and_then(|m| m.release.clone()),
                year: meta.and_then(|m| m.year.clone()),
                dev: meta.and_then(|m| m.dev.clone()),
                pub_name: meta.and_then(|m| m.pub_name.clone()),
                genres: meta.and_then(|m| m.genres.clone()),
                shots: meta.map(|m| m.shots.clone()).unwrap_or_default(),
                source_url: None,
            ..Default::default()
            };

            games.push(Game {
                id: format!("steam-{appid}"),
                appid: Some(appid.clone()),
                title: meta
                    .and_then(|m| m.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(title),
                source: GameSource::Steam,
                shelf_id: "pc".to_string(),
                installed: true,
                exe_path: None,
                launch_args: None,
                install_dir: installdir,
                size_bytes,
                steam_minutes,
                last_played,
                cover_path,
                cover_url: Some(format!(
                    "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                )),
                hero_path,
                hero_url: None,
                info,
            });
        }
    }

    games
}

#[derive(Debug, Deserialize)]
struct OwnedSnapshot {
    #[serde(default)]
    games: Vec<OwnedEntry>,
}

#[derive(Debug, Deserialize)]
struct OwnedEntry {
    id: String,
    title: String,
}

#[derive(Debug, Clone)]
pub struct LocalAppInfo {
    pub children: Vec<u32>,
    pub name: String,
    pub app_type: String,
    pub has_parent: bool,
    pub parent_id: Option<u32>,
}

struct BinCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BinCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn read_u32(&mut self) -> Option<u32> {
        let bytes: [u8; 4] = self.data.get(self.pos..self.pos + 4)?.try_into().ok()?;
        self.pos += 4;
        Some(u32::from_le_bytes(bytes))
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        if self.pos.checked_add(n)? > self.data.len() {
            return None;
        }
        self.pos += n;
        Some(())
    }

    fn read_cstr(&mut self) -> Option<String> {
        let start = self.pos;
        let rel_end = self.data[start..].iter().position(|&b| b == 0)?;
        self.pos = start + rel_end + 1;
        Some(String::from_utf8_lossy(&self.data[start..start + rel_end]).into_owned())
    }

    fn read_wstr(&mut self) -> Option<()> {
        while self.pos + 1 < self.data.len() {
            let u = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
            self.pos += 2;
            if u == 0 {
                return Some(());
            }
        }
        None
    }

    fn read_key(&mut self, strings: Option<&[&str]>) -> Option<String> {
        if let Some(tbl) = strings {
            let idx = self.read_u32()? as usize;
            tbl.get(idx).map(|s| (*s).to_string())
        } else {
            self.read_cstr()
        }
    }

    fn skip_map(&mut self, strings: Option<&[&str]>, depth: u8) -> Option<()> {
        if depth > 24 {
            return None;
        }
        loop {
            let tag = self.read_u8()?;
            if tag == 0x08 {
                return Some(());
            }
            let _ = self.read_key(strings)?;
            match tag {
                0x00 => self.skip_map(strings, depth + 1)?,
                0x01 => {
                    let _ = self.read_cstr()?;
                }
                0x02 | 0x03 | 0x04 | 0x06 => self.skip(4)?,
                0x05 => self.read_wstr()?,
                0x07 | 0x0A => self.skip(8)?,
                _ => return None,
            }
        }
    }

    fn read_common_fields(
        &mut self,
        strings: Option<&[&str]>,
        out: &mut LocalAppInfo,
        depth: u8,
    ) -> Option<()> {
        if depth > 16 {
            return self.skip_map(strings, depth);
        }
        loop {
            let tag = self.read_u8()?;
            if tag == 0x08 {
                return Some(());
            }
            let key = self.read_key(strings)?;
            match tag {
                0x00 => {
                    if key.eq_ignore_ascii_case("common") || key.eq_ignore_ascii_case("extended") {
                        self.read_common_fields(strings, out, depth + 1)?;
                    } else {
                        self.skip_map(strings, depth + 1)?;
                    }
                }
                0x01 => {
                    let val = self.read_cstr()?;
                    if key.eq_ignore_ascii_case("listofdlc") {
                        out.children.extend(val.split(',').take(8192)
                            .filter_map(|s|s.trim().parse::<u32>().ok()).filter(|id|*id!=0));
                    } else if key.eq_ignore_ascii_case("name") && out.name.is_empty() {
                        out.name = val;
                    } else if key.eq_ignore_ascii_case("type") {
                        out.app_type = val;
                    } else if key.eq_ignore_ascii_case("parent") && !val.trim().is_empty() {
                        out.has_parent = true;
                        out.parent_id = val.trim().parse::<u32>().ok().filter(|v|*v>0);
                    }
                }
                0x02 | 0x03 | 0x04 | 0x06 => {
                    if (tag == 0x02 || tag == 0x04) && key.eq_ignore_ascii_case("parent") {
                        let v = self.read_u32()?;
                        if v > 0 {
                            out.has_parent = true;
                            out.parent_id=Some(v);
                        }
                    } else {
                        self.skip(4)?;
                    }
                }
                0x05 => self.read_wstr()?,
                0x07 | 0x0A => self.skip(8)?,
                _ => return None,
            }
        }
    }
}

fn read_appinfo_common(blob: &[u8], strings: Option<&[&str]>) -> Option<LocalAppInfo> {
    let mut cur = BinCursor::new(blob);
    let mut info = LocalAppInfo {
        children: Vec::new(),
        name: String::new(),
        app_type: String::new(),
        has_parent: false,
        parent_id: None,
    };
    while cur.pos < cur.data.len() {
        let tag = cur.read_u8()?;
        if tag == 0x08 {
            break;
        }
        let key = cur.read_key(strings)?;
        match tag {
            0x00 => {
                if key.eq_ignore_ascii_case("appinfo") || key.eq_ignore_ascii_case("common") || key.eq_ignore_ascii_case("extended") {
                    cur.read_common_fields(strings, &mut info, 1)?;
                } else {
                    cur.skip_map(strings, 1)?;
                }
            }
            0x01 => {
                let _ = cur.read_cstr()?;
            }
            0x02 | 0x03 | 0x04 | 0x06 => cur.skip(4)?,
            0x05 => cur.read_wstr()?,
            0x07 | 0x0A => cur.skip(8)?,
            _ => break,
        }
    }
    if !info.name.is_empty() {
        Some(info)
    } else {
        None
    }
}

/// Parses a single Steam v42 sharded `appinfo_XX.vdf` (`0x0756442A`) into `out`.
pub fn parse_appinfo_v42_shard(data: &[u8], out: &mut HashMap<u32, LocalAppInfo>) {
    if data.len() < 44 {
        return;
    }
    let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if magic != 0x0756_442A {
        return;
    }
    let app_count = u32::from_le_bytes([data[16], data[17], data[18], data[19]]) as usize;
    let index_size = u32::from_le_bytes([data[20], data[21], data[22], data[23]]) as usize;
    let string_count = u32::from_le_bytes([data[24], data[25], data[26], data[27]]) as usize;
    let string_table_size = u32::from_le_bytes([data[28], data[29], data[30], data[31]]) as usize;
    let data_size = u32::from_le_bytes([data[32], data[33], data[34], data[35]]) as usize;

    if app_count == 0 || index_size < app_count * 12 {
        return;
    }
    let entry_size = index_size / app_count;
    let Some(st_start) = 44usize.checked_add(index_size) else {
        return;
    };
    let Some(dat_start) = st_start.checked_add(string_table_size) else {
        return;
    };
    let Some(dat_end) = dat_start.checked_add(data_size) else {
        return;
    };
    if dat_end > data.len() {
        return;
    }

    let mut strings: Vec<&str> = Vec::with_capacity(string_count.min(65536));
    for raw_s in data[st_start..dat_start].split(|&b| b == 0) {
        if strings.len() >= string_count {
            break;
        }
        strings.push(std::str::from_utf8(raw_s).unwrap_or(""));
    }

    for i in 0..app_count {
        let base = 44 + i * entry_size;
        if base + 12 > st_start {
            break;
        }
        let appid = u32::from_le_bytes([data[base], data[base + 1], data[base + 2], data[base + 3]]);
        let rel_off =
            u32::from_le_bytes([data[base + 4], data[base + 5], data[base + 6], data[base + 7]])
                as usize;
        let blob_size = u32::from_le_bytes([
            data[base + 8],
            data[base + 9],
            data[base + 10],
            data[base + 11],
        ]) as usize;

        if appid == 0 || blob_size <= 20 {
            continue;
        }
        let Some(b_start) = dat_start.checked_add(rel_off) else {
            continue;
        };
        let Some(b_end) = b_start.checked_add(blob_size) else {
            continue;
        };
        if b_end > dat_end {
            continue;
        }
        // Skip 20-byte SHA-1 hash preceding each shard's binary VDF payload
        let vdf_blob = &data[b_start + 20..b_end];
        if let Some(info) = read_appinfo_common(vdf_blob, Some(&strings)) {
            out.insert(appid, info);
        }
    }
}

fn parse_appinfo_legacy_monolithic(data: &[u8], out: &mut HashMap<u32, LocalAppInfo>) {
    if data.len() < 16 {
        return;
    }
    let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let (start_pos, strings_owned): (usize, Option<Vec<&str>>) = match magic {
        0x0756_4429 => {
            let st_off = u64::from_le_bytes(data[8..16].try_into().unwrap_or([0; 8])) as usize;
            if st_off >= data.len() || st_off + 4 > data.len() {
                return;
            }
            let cnt = u32::from_le_bytes(data[st_off..st_off + 4].try_into().unwrap_or([0; 4]))
                as usize;
            let mut tbl = Vec::with_capacity(cnt.min(65536));
            for s in data[st_off + 4..].split(|&b| b == 0) {
                if tbl.len() >= cnt {
                    break;
                }
                tbl.push(std::str::from_utf8(s).unwrap_or(""));
            }
            (16, Some(tbl))
        }
        0x0756_4428 => (8, None),
        _ => return,
    };

    let mut pos = start_pos;
    while pos + 8 <= data.len() {
        let appid = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap_or([0; 4]));
        if appid == 0 {
            break;
        }
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap_or([0; 4])) as usize;
        let Some(entry_end) = (pos + 8).checked_add(size) else {
            break;
        };
        if entry_end > data.len() {
            break;
        }
        // Entry body begins with 60 bytes of header before the binary VDF payload
        if size > 60 {
            let vdf_blob = &data[pos + 8 + 60..entry_end];
            if let Some(info) = read_appinfo_common(vdf_blob, strings_owned.as_deref()) {
                out.insert(appid, info);
            }
        }
        pos = entry_end;
    }
}

pub fn load_local_steam_appinfo(steam_root: &Path) -> HashMap<u32, LocalAppInfo> {
    let mut out = HashMap::new();
    let shard_dir = steam_root.join("appcache").join("appinfo");
    if shard_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&shard_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with("appinfo_") || !name.ends_with(".vdf") {
                    continue;
                }
                if let Ok(bytes) = fs::read(&p) {
                    parse_appinfo_v42_shard(&bytes, &mut out);
                }
            }
        }
    }
    if out.is_empty() {
        let monolithic = steam_root.join("appcache").join("appinfo.vdf");
        if let Ok(bytes) = fs::read(monolithic) {
            parse_appinfo_legacy_monolithic(&bytes, &mut out);
        }
    }
    out
}

fn build_uninstalled_steam_game(
    appid: &str,
    title: String,
    steam_root: Option<&Path>,
    meta: Option<&SteamInfoEntry>,
) -> Game {
    Game {
        id: format!("steam-{appid}"),
        appid: Some(appid.to_string()),
        title,
        source: GameSource::Steam,
        shelf_id: "new".to_string(),
        installed: false,
        exe_path: None,
        launch_args: None,
        install_dir: None,
        size_bytes: meta.and_then(|m| m.estimated_bytes).unwrap_or(0),
        steam_minutes: 0,
        last_played: 0,
        cover_path: steam_root.and_then(|r| find_steam_cover(r, appid)),
        cover_url: Some(format!(
            "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
        )),
        hero_path: steam_root.and_then(|r| find_steam_hero(r, appid)),
        hero_url: Some(format!(
            "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
        )),
        info: GameInfo {
            overview: meta.and_then(|m| m.overview.clone()),
            release: meta.and_then(|m| m.release.clone()),
            year: meta.and_then(|m| m.year.clone()),
            dev: meta.and_then(|m| m.dev.clone()),
            pub_name: meta.and_then(|m| m.pub_name.clone()),
            genres: meta.and_then(|m| m.genres.clone()),
            shots: meta.map(|m| m.shots.clone()).unwrap_or_default(),
            source_url: None,
            ..Default::default()
        },
    }
}

pub(crate) fn catalog_for_scan(cfg:&SteamConfig)->HashMap<u32,LocalAppInfo>{
    if !cfg.enabled{return HashMap::new()}
    resolve_steam_path(cfg).as_deref().map(load_local_steam_appinfo).unwrap_or_default()
}

pub(crate) fn link_addons(games:&mut Vec<Game>,catalog:&HashMap<u32,LocalAppInfo>){
    let mut children:HashMap<u32,Vec<(String,String)>>=HashMap::new();
    for (&id,item) in catalog{
        if !item.app_type.eq_ignore_ascii_case("dlc"){continue}
        if let Some(parent)=item.parent_id.filter(|n|*n!=id){
            children.entry(parent).or_default().push((id.to_string(),item.name.clone()));
        }
    }
    games.retain_mut(|g|{
        if g.source!=GameSource::Steam{return true}
        let Some(id)=g.appid.as_deref().and_then(|id|id.parse::<u32>().ok()) else{return true};
        if catalog.get(&id).is_some_and(|x|x.app_type.eq_ignore_ascii_case("dlc")){return false}
        let mut linked=children.remove(&id).unwrap_or_default();
        linked.append(&mut g.info.catalog_dlc);
        if let Some(record)=catalog.get(&id){
            for &child in &record.children{
                if child==id {continue}
                let meta=catalog.get(&child);
                if meta.is_some_and(|x|x.parent_id.is_some_and(|p|p!=id)){continue}
                linked.push((child.to_string(),meta.map_or_else(String::new,|x|x.name.clone())));
            }
        }
        if !g.installed {g.info.installed_dlc.clear()}
        for addon in &g.info.installed_dlc {
            if !linked.iter().any(|(item,_)|item==addon){
                let title=addon.parse::<u32>().ok().and_then(|n|catalog.get(&n)).map(|a|a.name.clone()).unwrap_or_default();
                linked.push((addon.clone(),title));
            }
        }
        linked.sort_by(|a,b|a.0.cmp(&b.0).then_with(||b.1.len().cmp(&a.1.len())));
        linked.dedup_by(|a,b|a.0==b.0);
        g.info.catalog_dlc=linked;
        true
    });
}

pub fn scan_owned_uninstalled_steam(cfg:&SteamConfig,installed_appids:&HashSet<String>)->Vec<Game>{
    let catalog=catalog_for_scan(cfg);
    scan_owned_with_catalog(cfg,installed_appids,&catalog)
}

pub(crate) fn scan_owned_with_catalog(cfg:&SteamConfig,installed_appids:&HashSet<String>,local_appinfo:&HashMap<u32,LocalAppInfo>)->Vec<Game>{
    if !cfg.enabled{return Vec::new()}
    let steam_root = resolve_steam_path(cfg);
    let info_map = load_steam_info_map();
    let account=steam_root.as_deref().and_then(active_steam_user_id).and_then(|s|s.parse::<u64>().ok()).map(|v|v+76561197960265728);
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    if let Ok(entries) = fs::read_dir(storage::data_dir()) {
        let snapshots:Vec<_>=entries.flatten().filter_map(|e|Some((snapshot_account(&e.file_name().to_string_lossy())?,e))).collect();
        let unique=snapshots.iter().filter(|(id,_)|*id!=0).count()==1;
        for (id,entry) in snapshots{
            if id!=0 && !account.map_or(unique,|current|current==id){continue}
            let Ok(raw) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(snap) = serde_json::from_str::<OwnedSnapshot>(&raw) else {
                continue;
            };
            for item in snap.games {
                if !crate::downloads::valid_id(&item.id)
                    || item.id.parse::<u32>().ok().and_then(|id|local_appinfo.get(&id)).is_some_and(|i|i.app_type.eq_ignore_ascii_case("dlc"))
                    || installed_appids.contains(&item.id) || !seen.insert(item.id.clone()) {
                    continue;
                }
                let title = if item.title.trim().is_empty() {
                    item.id
                        .parse::<u32>()
                        .ok()
                        .and_then(|id| local_appinfo.get(&id))
                        .map(|li| li.name.clone())
                        .unwrap_or(item.title)
                } else {
                    item.title
                };
                if cfg.hide_tools && is_steam_tool(&item.id, &title) {
                    continue;
                }
                out.push(build_uninstalled_steam_game(
                    &item.id,
                    title,
                    steam_root.as_deref(),
                    info_map.get(&item.id),
                ));
            }
        }
    }

    // Profile-local history can identify known games. Public art alone is not ownership evidence.
    // and resolve titles/types locally via Steam's appinfo cache (zero API key or network needed).
    if let Some(root) = steam_root.as_deref() {
        let mut offline_ids: Vec<String> = Vec::new();
        if let Some(uid3) = active_steam_user_id(root) {
            let lcfg = root.join("userdata").join(uid3).join("config").join("localconfig.vdf");
            if let Ok(raw) = fs::read_to_string(lcfg) {
                let tree = parse_vdf(&raw);
                let apps_node = tree
                    .get("UserLocalConfigStore")
                    .and_then(|n| n.get("Software"))
                    .and_then(|n| n.get("Valve"))
                    .and_then(|n| n.get("Steam"))
                    .and_then(|n| n.get("apps"));
                if let Some(app_entries) = apps_node.and_then(|n| n.as_map()) {
                    for (appid, _) in app_entries {
                        offline_ids.push(appid.clone());
                    }
                }
            }
        }
        for appid in offline_ids {
            if !appid.chars().all(|c| c.is_ascii_digit())
                || installed_appids.contains(&appid)
                || !seen.insert(appid.clone())
            {
                continue;
            }
            let Ok(id_u32) = appid.parse::<u32>() else {
                continue;
            };
            let title_opt = if let Some(li) = local_appinfo.get(&id_u32) {
                if !li.app_type.eq_ignore_ascii_case("game")
                    || li.has_parent
                    || li.name.trim().is_empty()
                {
                    None
                } else {
                    Some(li.name.clone())
                }
            } else {
                info_map
                    .get(&appid)
                    .and_then(|m| m.name.clone())
                    .filter(|t| !t.trim().is_empty())
            };
            let Some(title) = title_opt else {
                continue;
            };
            if cfg.hide_tools && is_steam_tool(&appid, &title) {
                continue;
            }
            out.push(build_uninstalled_steam_game(
                &appid,
                title,
                Some(root),
                info_map.get(&appid),
            ));
        }
    }
    out
}

// --- Binary KeyValues (UserGameStatsSchema_<appid>.bin) parser ---

#[derive(Debug, Clone)]
enum BinKv {
    Obj(HashMap<String, BinKv>),
    Str(String),
    U32(u32),
    U64(u64),
}

fn parse_bin_kv(bytes: &[u8]) -> Result<BinKv, ()> {
    let mut off = 0usize;

    fn read_cstr(bytes: &[u8], off: &mut usize) -> Result<String, ()> {
        let Some(rel_end) = bytes[*off..].iter().position(|&b| b == 0) else {
            return Err(());
        };
        let s = String::from_utf8_lossy(&bytes[*off..*off + rel_end]).to_string();
        *off += rel_end + 1;
        Ok(s)
    }

    fn read_obj(bytes: &[u8], off: &mut usize, depth: usize) -> Result<HashMap<String, BinKv>, ()> {
        if depth > 32 {
            return Err(());
        }
        let mut map = HashMap::new();
        while *off < bytes.len() {
            let t = bytes[*off];
            *off += 1;
            if t == 8 {
                break;
            }
            let key = read_cstr(bytes, off)?;
            let val = match t {
                0 => BinKv::Obj(read_obj(bytes, off, depth + 1)?),
                1 => BinKv::Str(read_cstr(bytes, off)?),
                2 | 3 | 4 | 6 => {
                    if *off + 4 > bytes.len() {
                        return Err(());
                    }
                    let v = u32::from_le_bytes(bytes[*off..*off + 4].try_into().unwrap());
                    *off += 4;
                    BinKv::U32(v)
                }
                7 | 10 => {
                    if *off + 8 > bytes.len() {
                        return Err(());
                    }
                    let v = u64::from_le_bytes(bytes[*off..*off + 8].try_into().unwrap());
                    *off += 8;
                    BinKv::U64(v)
                }
                _ => return Err(()),
            };
            map.insert(key, val);
        }
        Ok(map)
    }

    Ok(BinKv::Obj(read_obj(bytes, &mut off, 0)?))
}

#[derive(Debug, Clone)]
pub struct SchemaAchievement {
    pub id: String,
    pub stat_id: String,
    pub bit_index: u32,
    pub name: String,
    pub description: String,
    pub icon_url: Option<String>,
}

pub fn parse_steam_achievement_schema(bytes: &[u8], appid: &str, lang: Lang) -> Vec<SchemaAchievement> {
    let Ok(BinKv::Obj(root)) = parse_bin_kv(bytes) else {
        return Vec::new();
    };
    let Some(BinKv::Obj(app_obj)) = root.get(appid) else {
        return Vec::new();
    };
    let Some(BinKv::Obj(stats_obj)) = app_obj.get("stats") else {
        return Vec::new();
    };
    let lang_key = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };

    fn pick_localized(node: Option<&BinKv>, lang_key: &str) -> String {
        match node {
            Some(BinKv::Str(s)) => s.clone(),
            Some(BinKv::Obj(m)) => {
                if let Some(BinKv::Str(s)) = m.get(lang_key) {
                    if !s.is_empty() {
                        return s.clone();
                    }
                }
                if let Some(BinKv::Str(s)) = m.get("english") {
                    return s.clone();
                }
                String::new()
            }
            _ => String::new(),
        }
    }

    let mut items = Vec::new();
    for (stat_id, stat) in stats_obj {
        let BinKv::Obj(stat_map) = stat else {
            continue;
        };
        let Some(BinKv::Obj(bits)) = stat_map.get("bits") else {
            continue;
        };
        let mut sorted_bits: Vec<(&String, &BinKv)> = bits.iter().collect();
        sorted_bits.sort_by_key(|(k, _)| k.parse::<u32>().unwrap_or(u32::MAX));
        for (bit_key, bit) in sorted_bits {
            let BinKv::Obj(bit_map) = bit else {
                continue;
            };
            let bit_index = bit_key.parse::<u32>().unwrap_or(0);
            let Some(BinKv::Str(id)) = bit_map.get("name") else {
                continue;
            };
            let Some(BinKv::Obj(display)) = bit_map.get("display") else {
                continue;
            };
            let name = pick_localized(display.get("name"), lang_key);
            let description = pick_localized(display.get("desc"), lang_key);
            let icon_url = match display.get("icon") {
                Some(BinKv::Str(icon)) if !icon.is_empty() => Some(format!(
                    "https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/{appid}/{icon}"
                )),
                _ => None,
            };
            items.push(SchemaAchievement {
                id: id.clone(),
                stat_id: stat_id.clone(),
                bit_index,
                name: if name.is_empty() { id.clone() } else { name },
                description,
                icon_url,
            });
        }
    }
    items
}

#[derive(Debug, Deserialize)]
struct RarityFile {
    #[serde(default)]
    values: HashMap<String, f32>,
}

fn load_cached_rarity(appid: &str) -> HashMap<String, f32> {
    let path = storage::data_dir()
        .join("steam-art")
        .join(format!("rarity-{appid}.json"));
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(rf) = serde_json::from_str::<RarityFile>(&raw) {
            return rf.values;
        }
    }
    HashMap::new()
}

pub fn local_stats_mtime(
    cfg: &SteamConfig,
    appid: &str,
) -> Option<(Option<std::time::SystemTime>, Option<std::time::SystemTime>)> {
    let root = resolve_steam_path(cfg)?;
    let dir = root.join("appcache").join("stats");
    let modified = |file: String| fs::metadata(dir.join(file)).ok()?.modified().ok();
    let schema = modified(format!("UserGameStatsSchema_{appid}.bin"));
    let stats = active_steam_user_id(&root)
        .and_then(|uid| modified(format!("UserGameStats_{uid}_{appid}.bin")));
    (schema.is_some() || stats.is_some()).then_some((schema, stats))
}

pub fn parse_user_game_stats_unlocks(bytes: &[u8]) -> HashMap<(String, u32), u64> {
    let mut unlocks: HashMap<(String, u32), u64> = HashMap::new();
    let Ok(BinKv::Obj(root)) = parse_bin_kv(bytes) else {
        return unlocks;
    };

    let stats_map = match root.get("cache") {
        Some(BinKv::Obj(c)) => c,
        _ => &root,
    };

    for (stat_id, entry) in stats_map {
        let BinKv::Obj(stat_obj) = entry else {
            continue;
        };
        if let Some(BinKv::U32(mask)) = stat_obj.get("data") {
            if *mask != 0 {
                for bit in 0..32u32 {
                    if (mask & (1u32 << bit)) != 0 {
                        unlocks.entry((stat_id.clone(), bit)).or_insert(1);
                    }
                }
            }
        }
        if let Some(BinKv::Obj(times)) = stat_obj.get("AchievementTimes") {
            for (bit_key, ts_node) in times {
                if let (Ok(bit), BinKv::U32(ts)) = (bit_key.parse::<u32>(), ts_node) {
                    if *ts > 0 {
                        unlocks.insert((stat_id.clone(), bit), *ts as u64);
                    }
                }
            }
        }
    }

    unlocks
}

fn read_local_steam_unlocks(
    steam_root: &Path,
    user_id: &str,
    appid: &str,
) -> HashMap<(String, u32), u64> {
    let path = steam_root
        .join("appcache")
        .join("stats")
        .join(format!("UserGameStats_{user_id}_{appid}.bin"));
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    parse_user_game_stats_unlocks(&bytes)
}

pub fn load_local_steam_achievements(
    cfg: &SteamConfig,
    appid: &str,
    lang: Lang,
) -> Option<AchievementSummary> {
    let steam_root = resolve_steam_path(cfg)?;
    let schema_path = steam_root
        .join("appcache")
        .join("stats")
        .join(format!("UserGameStatsSchema_{appid}.bin"));
    let bytes = fs::read(schema_path).ok()?;
    let schema = parse_steam_achievement_schema(&bytes, appid, lang);
    if schema.is_empty() {
        return None;
    }
    let unlocks = active_steam_user_id(&steam_root)
        .map(|uid| read_local_steam_unlocks(&steam_root, &uid, appid))
        .unwrap_or_default();
    let rarity = load_cached_rarity(appid);

    let mut unlocked_count = 0usize;
    let items: Vec<Achievement> = schema
        .into_iter()
        .map(|s| {
            let unlock_time = unlocks
                .get(&(s.stat_id.clone(), s.bit_index))
                .copied()
                .unwrap_or(0);
            let unlocked = unlock_time > 0;
            if unlocked {
                unlocked_count += 1;
            }
            Achievement {
                rarity_pct: rarity.get(&s.id).copied(),
                id: s.id,
                name: s.name,
                description: s.description,
                unlocked,
                unlock_time,
                icon_url: s.icon_url,
            }
        })
        .collect();

    Some(AchievementSummary {
        total: items.len(),
        unlocked: unlocked_count,
        items,
        unavailable_reason: None,
    })
}

pub fn read_cached_synopsis(appid: &str, lang: Lang) -> Option<String> {
    let key = storage::synopsis_cache_key(appid, lang);
    if let Some(s) = storage::read_localized_text(&key).filter(|s| !s.trim().is_empty()) {
        return Some(s);
    }
    let l = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };
    let pub_path = storage::data_dir()
        .join("localized-game-text")
        .join(format!("publisher-copy-{appid}-{l}.json"));
    if let Ok(raw) = fs::read_to_string(pub_path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(short) = v
                .get("value")
                .and_then(|x| x.get("short"))
                .and_then(|x| x.as_str())
            {
                return (!short.trim().is_empty()).then(|| storage::decode_basic_html_entities(short));
            }
        }
    }
    None
}

pub async fn fetch_store_synopsis(appid: &str, lang: Lang) -> Option<String> {
    if let Some(cached) = read_cached_synopsis(appid, lang) {
        return Some(cached);
    }
    let result = request_synopsis(appid, lang).await;
    result.or_else(|| match lang {
        Lang::It => read_cached_synopsis(appid, Lang::En),
        Lang::En => None,
    })
}

async fn request_synopsis(appid: &str, lang: Lang) -> Option<String> {
    let l = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={l}");
    let client = crate::net::Client::builder("steam-library")
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let entry = json.get(appid)?;
    if entry.get("success")?.as_bool() != Some(true) {
        return None;
    }
    let desc = entry
        .get("data")?
        .get("short_description")?
        .as_str()?
        .trim();
    if desc.is_empty() {
        return None;
    }
    let clean = storage::decode_basic_html_entities(desc);
    let key = storage::synopsis_cache_key(appid, lang);
    storage::write_localized_text(&key, &clean);
    Some(clean)
}

pub async fn fetch_live_steam_achievements(
    cfg: &SteamConfig,
    appid: &str,
    lang: Lang,
) -> Option<AchievementSummary> {
    let mut summary = load_local_steam_achievements(cfg, appid, lang).unwrap_or_default();
    let Ok(client) = crate::net::Client::builder("steam-library")
        .timeout(std::time::Duration::from_secs(6))
        .build()
    else {
        return (!summary.items.is_empty()).then_some(summary);
    };

    // Fetch global rarity percentages if missing
    if summary.items.iter().any(|a| a.rarity_pct.is_none()) {
        let rarity_url = format!(
            "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={appid}"
        );
        if let Ok(resp) = client.get(rarity_url).send().await {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(list) = json
                    .get("achievementpercentages")
                    .and_then(|x| x.get("achievements"))
                    .and_then(|x| x.as_array())
                {
                    let mut map = HashMap::new();
                    for item in list {
                        if let (Some(name), Some(pct)) = (
                            item.get("name").and_then(|x| x.as_str()),
                            item.get("percent").and_then(|x| x.as_f64()),
                        ) {
                            map.insert(name.to_string(), pct as f32);
                        }
                    }
                    for a in &mut summary.items {
                        if let Some(p) = map.get(&a.id) {
                            a.rarity_pct = Some(*p);
                        }
                    }
                    let cache_path = storage::data_dir()
                        .join("steam-art")
                        .join(format!("rarity-{appid}.json"));
                    let payload = serde_json::json!({
                        "at": chrono::Utc::now().timestamp_millis(),
                        "values": map,
                    });
                    if let Ok(bytes) = serde_json::to_vec(&payload) {
                        let _ = storage::atomic_write_bytes(&cache_path, &bytes);
                    }
                }
            }
        }
    }

    // Online sync: use Web API if configured, else public Steam Community XML feed
    if let Some(steam_root) = resolve_steam_path(cfg) {
        if let Some(uid3) = active_steam_user_id(&steam_root) {
            if let Ok(u3) = uid3.parse::<u64>() {
                let steamid64 = u3 + 76561197960265728;
                if !cfg.web_api_key.trim().is_empty() {
                    let l = match lang {
                        Lang::En => "english",
                        Lang::It => "italian",
                    };
                    let url = format!(
                        "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?appid={appid}&steamid={steamid64}&l={l}"
                    );
                    if let Ok(resp) = client.get(url).header("x-webapi-key",cfg.web_api_key.trim()).send().await {
                        if let Ok(json) = resp.json::<serde_json::Value>().await {
                            if let Some(achs) = json
                                .get("playerstats")
                                .and_then(|x| x.get("achievements"))
                                .and_then(|x| x.as_array())
                            {
                                // The player response can contain definitions that the desktop
                                // client has not cached yet. Fetch public artwork only for a gap.
                                if !achs.is_empty() && (summary.items.len() < achs.len()
                                    || summary.items.iter().any(|a| a.icon_url.is_none()))
                                {
                                    let url = format!("https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?appid={appid}&l={l}");
                                    let definitions = match client.get(url)
                                        .header("x-webapi-key", cfg.web_api_key.trim()).send().await {
                                        Ok(r) if r.status().is_success() => r.json::<serde_json::Value>().await.ok(),
                                        _ => None,
                                    };
                                    let rows = definitions.as_ref()
                                        .and_then(|v| v.pointer("/game/availableGameStats/achievements"))
                                        .and_then(|v| v.as_array()).map(Vec::as_slice).unwrap_or_default();
                                    supplement_player_rows(&mut summary, achs, rows);
                                }
                                let mut unlock_map = HashMap::new();
                                for a in achs {
                                    if let (Some(apiname), Some(achieved)) = (
                                        a.get("apiname").and_then(|x| x.as_str()),
                                        a.get("achieved").and_then(|x| x.as_u64()),
                                    ) {
                                        if achieved == 1 {
                                            let ts = a
                                                .get("unlocktime")
                                                .and_then(|x| x.as_u64())
                                                .unwrap_or(1);
                                            unlock_map.insert(apiname.to_string(), ts);
                                        }
                                    }
                                }
                                apply_unlock_map(&mut summary, &unlock_map);
                            }
                        }
                    }
                } else {
                    let url = format!(
                        "https://steamcommunity.com/profiles/{steamid64}/stats/{appid}/?xml=1"
                    );
                    if let Ok(resp) = client.get(url).send().await {
                        if resp.status().is_success() {
                            if let Ok(xml) = resp.text().await {
                                supplement_community_rows(&mut summary, &xml);
                                let unlock_map = parse_community_xml_unlocks(&xml);
                                if !unlock_map.is_empty() {
                                    apply_unlock_map(&mut summary, &unlock_map);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if summary.items.is_empty() {
        None
    } else {
        Some(summary)
    }
}

// A global schema alone says nothing about a player's unlocks. Only add
// rows with an explicit player status, joined by API name, never position.
fn supplement_player_rows(
    summary: &mut AchievementSummary,
    players: &[serde_json::Value],
    definitions: &[serde_json::Value],
) {
    let defs: HashMap<_, _> = definitions.iter()
        .filter_map(|row| Some((row.get("name")?.as_str()?, row))).collect();
    let mut positions: HashMap<_, _> = summary.items.iter().enumerate()
        .map(|(i, a)| (a.id.clone(), i)).collect();
    for player in players {
        let Some(id) = player["apiname"].as_str().filter(|v| !v.is_empty()) else {continue};
        let Some(status @ (0 | 1)) = player["achieved"].as_u64() else {continue};
        let def = defs.get(id).copied();
        let icon = def.and_then(|v| v["icon"].as_str())
            .filter(|url| url.starts_with("https://")).map(str::to_owned);
        if let Some(&i) = positions.get(id) {
            let item = &mut summary.items[i];
            if item.icon_url.is_none() { item.icon_url = icon; }
            continue;
        }
        let name = player["name"].as_str().filter(|s| !s.is_empty())
            .or_else(|| def.and_then(|v| v["displayName"].as_str())).unwrap_or(id);
        let description = player["description"].as_str()
            .or_else(|| def.and_then(|v| v["description"].as_str())).unwrap_or_default();
        positions.insert(id.to_owned(), summary.items.len());
        summary.items.push(Achievement {
            id: id.into(), name: name.into(), description: description.into(),
            unlocked: status == 1, unlock_time: player["unlocktime"].as_u64().unwrap_or_default(),
            icon_url: icon, rarity_pct: None,
        });
    }
    summary.total = summary.items.len();
    summary.unlocked = summary.items.iter().filter(|a| a.unlocked).count();
}

fn supplement_community_rows(summary: &mut AchievementSummary, xml: &str) {
    if !summary.items.is_empty() && summary.items.iter().all(|a| a.icon_url.is_some()) {
        return;
    }
    let mut players = Vec::new();
    let mut definitions = Vec::new();
    for entry in xml.split("<achievement ").skip(1) {
        let Some((block, _)) = entry.split_once("</achievement>") else {continue};
        let Some((attrs, _)) = block.split_once('>') else {continue};
        let Some(id) = extract_xml_tag(block, "apiname") else {continue};
        let status = if attrs.contains("closed=\"1\"") { 1 }
            else if attrs.contains("closed=\"0\"") { 0 } else {continue};
        players.push(serde_json::json!({
            "apiname": id, "achieved": status, "name": extract_xml_tag(block, "name"),
            "description": extract_xml_tag(block, "description"),
        }));
        definitions.push(serde_json::json!({
            "name": id, "icon": extract_xml_tag(block, "iconClosed"),
        }));
    }
    supplement_player_rows(summary, &players, &definitions);
}

fn apply_unlock_map(summary: &mut AchievementSummary, unlock_map: &HashMap<String, u64>) {
    let mut cnt = 0usize;
    for item in &mut summary.items {
        if let Some(&ts) = unlock_map.get(&item.id) {
            item.unlocked = true;
            if item.unlock_time <= 1 {
                item.unlock_time = ts;
            }
        }
        if item.unlocked {
            cnt += 1;
        }
    }
    summary.unlocked = cnt;
}

pub fn parse_community_xml_unlocks(xml: &str) -> HashMap<String, u64> {
    let mut map = HashMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<achievement ") {
        let after = &rest[start..];
        let Some(end) = after.find("</achievement>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + "</achievement>".len()..];
        if !block.contains("closed=\"1\"") {
            continue;
        }
        if let Some(apiname) = extract_xml_tag(block, "apiname") {
            let ts = extract_xml_tag(block, "unlockTimestamp")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(1);
            map.insert(apiname, ts);
        }
    }
    map
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = block.find(&open)? + open.len();
    let e = block[s..].find(&close)? + s;
    let raw = block[s..e].trim();
    let cleaned = raw
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(raw);
    Some(cleaned.to_string())
}

pub async fn enrich_missing_steam_library(
    cfg: SteamConfig,
    mut games: Vec<Game>,
    lang: Lang,
) -> Vec<Game> {
    if !cfg.enabled {
        return games;
    }
    let Ok(client) = crate::net::Client::builder("steam-library")
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return games;
    };

    let l_str = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };

    let mut info_map = load_steam_info_map();
    let mut info_dirty = false;

    // Auto-import/refresh installed Steam games missing Store metadata, HD cover, or wallpaper
    for g in &mut games {
        if g.source != GameSource::Steam || !g.installed {
            continue;
        }
        let Some(appid) = g.appid.clone() else {
            continue;
        };

        let needs_meta = g.info.overview.as_deref().unwrap_or("").is_empty()
            || g.info.dev.as_deref().unwrap_or("").is_empty()
            || g.info.genres.as_deref().unwrap_or("").is_empty()
            || g.info.release.as_deref().unwrap_or("").is_empty();

        if needs_meta {
            let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={l_str}");
            if let Ok(resp) = client.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if let Some(entry) = json.get(&appid) {
                            if entry.get("success").and_then(|x| x.as_bool()) == Some(true) {
                                if let Some(data) = entry.get("data") {
                                    let name = data.get("name").and_then(|x| x.as_str()).map(|s| s.trim().to_string());
                                    let release_raw = data.get("release_date").and_then(|r| r.get("date")).and_then(|x| x.as_str()).map(|s| s.trim().to_string());
                                    let year = release_raw.as_deref().and_then(|r| {
                                        r.split(|c: char| !c.is_ascii_digit())
                                            .find(|p| p.len() == 4)
                                            .map(|y| y.to_string())
                                    });
                                    let dev = data.get("developers").and_then(|x| x.as_array()).map(|arr| {
                                        arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")
                                    }).filter(|s| !s.is_empty());
                                    let pub_name = data.get("publishers").and_then(|x| x.as_array()).map(|arr| {
                                        arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")
                                    }).filter(|s| !s.is_empty());
                                    let genres = data.get("genres").and_then(|x| x.as_array()).map(|arr| {
                                        arr.iter()
                                            .filter_map(|v| v.get("description").and_then(|d| d.as_str()))
                                            .collect::<Vec<_>>()
                                            .join("; ")
                                    }).filter(|s| !s.is_empty());
                                    let overview = data.get("short_description").and_then(|x| x.as_str())
                                        .map(storage::decode_basic_html_entities)
                                        .filter(|s| !s.is_empty());
                                    let shots: Vec<String> = data.get("screenshots")
                                        .and_then(|x| x.as_array())
                                        .map(|arr| {
                                            arr.iter()
                                                .take(5)
                                                .filter_map(|s| s.get("path_full").and_then(|u| u.as_str()).map(|u| u.to_string()))
                                                .collect()
                                        })
                                        .unwrap_or_default();

                                    let est_req_bytes = data
                                        .get("pc_requirements")
                                        .and_then(|r| r.get("minimum"))
                                        .and_then(|x| x.as_str())
                                        .and_then(parse_storage_requirement_bytes);

                                    if let Some(ref ov) = overview {
                                        let key = storage::synopsis_cache_key(&appid, lang);
                                        storage::write_localized_text(&key, ov);
                                    }

                                    let mut merged = info_map.get(&appid).cloned().unwrap_or_default();
                                    if name.is_some() { merged.name = name.clone(); }
                                    if release_raw.is_some() { merged.release = release_raw.clone(); }
                                    if year.is_some() { merged.year = year.clone(); }
                                    if dev.is_some() { merged.dev = dev.clone(); }
                                    if pub_name.is_some() { merged.pub_name = pub_name.clone(); }
                                    if genres.is_some() { merged.genres = genres.clone(); }
                                    if overview.is_some() { merged.overview = overview.clone(); }
                                    if !shots.is_empty() { merged.shots = shots.clone(); }
                                    if est_req_bytes.is_some() { merged.estimated_bytes = est_req_bytes; }
                                    info_map.insert(appid.clone(), merged);
                                    info_dirty = true;

                                    if let Some(n) = name.filter(|s| !s.is_empty()) {
                                        g.title = n;
                                    }
                                    if g.info.overview.as_deref().unwrap_or("").is_empty() { g.info.overview = overview; }
                                    if g.info.release.as_deref().unwrap_or("").is_empty() { g.info.release = release_raw; }
                                    if g.info.year.as_deref().unwrap_or("").is_empty() { g.info.year = year; }
                                    if g.info.dev.as_deref().unwrap_or("").is_empty() { g.info.dev = dev; }
                                    if g.info.pub_name.as_deref().unwrap_or("").is_empty() { g.info.pub_name = pub_name; }
                                    if g.info.genres.as_deref().unwrap_or("").is_empty() { g.info.genres = genres; }
                                    if g.info.shots.is_empty() && !shots.is_empty() { g.info.shots = shots; }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Download HD Steam cover locally if missing
        let art_dir = storage::data_dir().join("steam-art");
        let art_2x = art_dir.join(format!("{appid}_2x.jpg"));
        if !art_2x.exists() && g.cover_path.is_none() {
            let cover_url = format!(
                "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
            );
            if let Ok(resp) = client.get(&cover_url).send().await {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        if bytes.len() > 2048 && storage::atomic_write_bytes(&art_2x, &bytes).is_ok() {
                            g.cover_path = Some(art_2x.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }

        // Download Steam library_hero.jpg if game has no local hero/wallpaper
        if g.hero_path.is_none() && crate::media::list_wallpapers(&g.id).is_empty() {
            let wp_dir = storage::data_dir().join("game-wallpapers").join(&g.id);
            let wp_file = wp_dir.join("hero.jpg");
            if !wp_file.exists() {
                let hero_url = format!(
                    "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                );
                if let Ok(resp) = client.get(&hero_url).send().await {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            if bytes.len() > 4096 && storage::atomic_write_bytes(&wp_file, &bytes).is_ok() {
                                g.hero_path = Some(wp_file.to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    if info_dirty {
        if let Ok(bytes) = serde_json::to_vec_pretty(&info_map) {
            let _ = storage::atomic_write_bytes(&storage::data_dir().join("steam-info.json"), &bytes);
        }
    }

    // Refresh owned Steam list in background so newly bought PC titles appear under New Games
    if let Some(steam_root) = resolve_steam_path(&cfg) {
        if let Some(uid3) = active_steam_user_id(&steam_root) {
            if let Ok(u3) = uid3.parse::<u64>() {
                let steamid64 = u3 + 76561197960265728;
                let owned_url = if !cfg.web_api_key.trim().is_empty() {
                    Some(format!(
                        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?steamid={steamid64}&include_appinfo=1&include_played_free_games=1"
                    ))
                } else {
                    Some(format!(
                        "https://steamcommunity.com/profiles/{steamid64}/games/?tab=all&xml=1"
                    ))
                };
                if let Some(url) = owned_url {
                    let mut request = client.get(url);
                    if !cfg.web_api_key.trim().is_empty() {
                        request = request.header("x-webapi-key",cfg.web_api_key.trim());
                    }
                    if let Ok(resp) = request.send().await {
                        if resp.status().is_success() {
                            if let Ok(body) = resp.text().await {
                                let parsed_entries: Vec<serde_json::Value> = if !cfg.web_api_key.trim().is_empty() {
                                    serde_json::from_str::<serde_json::Value>(&body)
                                        .ok()
                                        .and_then(|j| j.get("response")?.get("games")?.as_array().cloned())
                                        .unwrap_or_default()
                                        .into_iter()
                                        .filter_map(|item| {
                                            let id = item.get("appid")?.as_u64()?.to_string();
                                            let title = item.get("name")?.as_str()?.to_string();
                                            Some(serde_json::json!({ "id": id, "title": title }))
                                        })
                                        .collect()
                                } else {
                                    parse_community_games_xml(&body)
                                };
                                if !parsed_entries.is_empty() {
                                    let payload = serde_json::json!({
                                        "at": chrono::Utc::now().timestamp_millis(),
                                        "games": parsed_entries,
                                        "source": "auto-sync"
                                    });
                                    if let Ok(bytes) = serde_json::to_vec(&payload) {
                                        let _ = storage::atomic_write_bytes(
                                            &storage::data_dir().join(format!("owned-{steamid64}.json")),
                                            &bytes,
                                        );
                                        let existing_ids: HashSet<String> = games
                                            .iter()
                                            .filter(|g| g.source == GameSource::Steam)
                                            .filter_map(|g| g.appid.clone())
                                            .collect();
                                        let newly_found = scan_owned_uninstalled_steam(&cfg, &existing_ids);
                                        for ng in newly_found {
                                            if !games.iter().any(|g| g.id == ng.id) {
                                                games.push(ng);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    games
}

fn parse_community_games_xml(xml: &str) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<game>") {
        let after = &rest[start..];
        let Some(end) = after.find("</game>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + "</game>".len()..];
        if let (Some(id), Some(title)) = (
            extract_xml_tag(block, "appID"),
            extract_xml_tag(block, "name"),
        ) {
            if !id.is_empty() && !title.is_empty() {
                out.push(serde_json::json!({ "id": id, "title": title }));
            }
        }
    }
    out
}

pub fn sanitize_category_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| c < '\u{2190}' && c != '\u{200D}')
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_steam_collections_json(raw: &str) -> Vec<crate::model::GameCategory> {
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in arr {
        let Some(pair) = entry.as_array() else {
            continue;
        };
        if pair.len() < 2 {
            continue;
        }
        let Some(key) = pair[0].as_str() else {
            continue;
        };
        if !key.starts_with("user-collections.uc-") {
            continue;
        }
        let meta = &pair[1];
        if meta.get("is_deleted").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let Some(val_str) = meta.get("value").and_then(|v| v.as_str()) else {
            continue;
        };
        if val_str.trim().is_empty() {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<serde_json::Value>(val_str) else {
            continue;
        };
        let raw_name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let name = sanitize_category_name(raw_name);
        if name.is_empty() {
            continue;
        }
        let steam_id = obj
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| key.trim_start_matches("user-collections.").to_string());
        let removed: HashSet<u64> = obj
            .get("removed")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
            .unwrap_or_default();
        let mut game_ids = Vec::new();
        if let Some(added) = obj.get("added").and_then(|v| v.as_array()) {
            for item in added {
                if let Some(appid) = item.as_u64() {
                    if !removed.contains(&appid) {
                        let gid = format!("steam-{appid}");
                        if !game_ids.contains(&gid) {
                            game_ids.push(gid);
                        }
                    }
                }
            }
        }
        out.push(crate::model::GameCategory {
            id: format!("steam-col-{steam_id}"),
            name,
            game_ids,
            steam_collection_id: Some(steam_id),
            pinned: false,
        });
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn load_steam_collections(cfg: &SteamConfig) -> Vec<crate::model::GameCategory> {
    let Some(steam_root) = resolve_steam_path(cfg) else {
        return Vec::new();
    };
    let Some(uid3) = active_steam_user_id(&steam_root) else {
        return Vec::new();
    };
    let path = steam_root
        .join("userdata")
        .join(&uid3)
        .join("config")
        .join("cloudstorage")
        .join("cloud-storage-namespace-1.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_steam_collections_json(&raw)
}

pub fn parse_steam_download_manifest(
    raw: &str,
    steamapps: &Path,
) -> Option<crate::model::DownloadSnapshot> {
    let tree = parse_vdf(raw);
    let app_state = tree.get("AppState")?;
    let appid = app_state
        .get_str("appid")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    let title = app_state
        .get_str("name")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Steam {appid}"));
    if is_steam_tool(&appid, &title) {
        return None;
    }
    let state_flags = app_state
        .get_str("StateFlags")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    // Running (0x100), paused (0x200), started (0x400). Uninstall,
    // backup and running the game are not downloads.
    if state_flags & (1 | 2048 | 4096) != 0 || state_flags & (8 | 256 | 512 | 1024 | 0xfe0000) == 0
    {
        return None;
    }
    let counter = |done: &str, total: &str| {
        let d = app_state.get_str(done)?.trim().parse::<u64>().ok()?;
        let t = app_state.get_str(total)?.trim().parse::<u64>().ok()?;
        (t > 0 && d <= t).then_some((d, t))
    };
    let (bytes_downloaded, bytes_to_download) =
        counter("BytesDownloaded", "BytesToDownload").unwrap_or_default();
    let staged = counter("BytesStaged", "BytesToStage");
    let paused = state_flags & 512 != 0 && state_flags & 256 == 0;
    let phase = if paused {
        "Paused"
    } else if state_flags & 0x400000 != 0 {
        "Committing"
    } else if state_flags & 0x20000 != 0 {
        "Verifying"
    } else if state_flags & 0x80000 != 0 {
        "Preallocating"
    } else if bytes_to_download > 0 && bytes_downloaded == bytes_to_download {
        if staged.is_some_and(|(d, t)| d < t) {
            "Staging"
        } else {
            "Finishing"
        }
    } else if state_flags & 0x100000 != 0 {
        "Downloading"
    } else if state_flags & 0x200000 != 0 {
        "Staging"
    } else if state_flags & 256 != 0 {
        "Preparing"
    } else if state_flags & 8 != 0 {
        "Queued"
    } else {
        "Started"
    };
    let install_dir = app_state
        .get_str("installdir")
        .map(|d| d.trim())
        .filter(|d| !d.is_empty())
        .map(|d| {
            steamapps
                .join("common")
                .join(d)
                .to_string_lossy()
                .to_string()
        });

    Some(crate::model::DownloadSnapshot {
        appid,
        title,
        bytes_downloaded,
        bytes_to_download,
        state_flags,
        paused,
        staged,
        phase: phase.into(),
        library: steamapps.to_string_lossy().into_owned(),
        target_build: app_state
            .get_str("TargetBuildID")
            .unwrap_or_default()
            .into(),
        install_dir,
        ..Default::default()
    })
}

fn scan_tokens_size(tokens: &[&str], reverse: bool) -> Option<u64> {
    let parse = |i: usize| {
        let token = tokens[i].trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let end = token.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
            .unwrap_or(token.len());
        let (number, suffix) = token.split_at(end);
        let value = number.replace(',', ".").parse::<f64>().ok()?;
        let unit = if suffix.is_empty() {
            tokens.get(i + 1)?.trim_matches(|c: char| !c.is_ascii_alphanumeric())
        } else {
            suffix
        };
        let mult = match unit.to_ascii_lowercase().as_str() {
            "tb" => 1024_u64.pow(4),
            "gb" => 1024_u64.pow(3),
            "mb" => 1024_u64.pow(2),
            _ => return None,
        };
        (value > 0.0 && value < 20_000.0).then_some((value * mult as f64).round() as u64)
    };
    if reverse {
        (0..tokens.len()).rev().find_map(parse)
    } else {
        (0..tokens.len()).find_map(parse)
    }
}

/// Extracts storage requirement (e.g. "Storage: 65 GB available space") from Steam HTML requirements.
pub fn parse_storage_requirement_bytes(raw_html: &str) -> Option<u64> {
    let mut plain = String::with_capacity(raw_html.len());
    let mut in_tag = false;
    for ch in raw_html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                plain.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => plain.push(ch),
            _ => {}
        }
    }
    let decoded = storage::decode_basic_html_entities(&plain);
    let lower = decoded.to_ascii_lowercase();
    let start_idx = ["storage", "hard drive", "hard disk", "disk space", "available space", "spazio", "archiviazione"]
        .iter()
        .filter_map(|kw| lower.find(kw))
        .min()?;
    let after_tokens: Vec<&str> = decoded[start_idx..]
        .split_whitespace()
        .take_while(|word| !matches!(word.trim_end_matches(':').to_ascii_lowercase().as_str(), "memory" | "video" | "graphics" | "additional" | "processor" | "directx" | "ram"))
        .take(10)
        .collect();
    if let Some(b) = scan_tokens_size(&after_tokens, false) {
        return Some(b);
    }
    if start_idx > 0 {
        let before_tokens: Vec<&str> = decoded[..start_idx].split_whitespace().collect();
        if before_tokens.last().is_some_and(|s|s.eq_ignore_ascii_case("ram")) {
            return None;
        }
        let tail_start = before_tokens.len().saturating_sub(2);
        if let Some(b) = scan_tokens_size(&before_tokens[tail_start..], true) {
            return Some(b);
        }
    }
    None
}

/// Fetches an estimated install size for an uninstalled Steam AppID via `store.steampowered.com/api/appdetails`
/// (returning cached `steam-info.json` size first when available).
pub async fn fetch_steam_estimated_size_bytes(appid: &str) -> Option<u64> {
    let id = appid.trim();
    if !crate::downloads::valid_id(id) {
        return None;
    }
    let info_map = load_steam_info_map();
    if let Some(cached) = info_map.get(id).and_then(|e| e.estimated_bytes).filter(|&b| b > 0) {
        return Some(cached);
    }
    let client = crate::net::Client::builder("steam-library")
        .timeout(std::time::Duration::from_secs(7))
        .build()
        .ok()?;
    // The filtered endpoint can return success with an empty data object.
    let url = format!("https://store.steampowered.com/api/appdetails?appids={id}&l=english");
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let data = json.get(id)?.get("data")?;
    let min_html = data
        .get("pc_requirements")
        .and_then(|p| p.get("minimum"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let rec_html = data
        .get("pc_requirements")
        .and_then(|p| p.get("recommended"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bytes = parse_storage_requirement_bytes(min_html)
        .or_else(|| parse_storage_requirement_bytes(rec_html))?;
    // The library scan can update the metadata while the request is in flight.
    let mut info_map = load_steam_info_map();
    let entry = info_map.entry(id.to_string()).or_default();
    entry.estimated_bytes = Some(bytes);
    if let Ok(raw) = serde_json::to_vec_pretty(&info_map) {
        let _ = storage::atomic_write_bytes(&storage::data_dir().join("steam-info.json"), &raw);
    }
    Some(bytes)
}

/// Checks directly on disk whether a Steam AppID still has an installed manifest + game directory.
fn valid_install_leaf(raw:&str)->bool{
    !raw.is_empty() && raw!="." && raw!=".." && !raw.contains(['/', '\\', ':', '\0'])
}

pub fn is_steam_game_still_installed(cfg: &SteamConfig, appid: &str) -> bool {
    if !crate::downloads::valid_id(appid){return false}
    if !cfg.enabled {
        return false;
    }
    let Some(steam_root) = resolve_steam_path(cfg) else {
        return true; // If Steam path isn't detectable, do not block launch
    };
    let manifest_name = format!("appmanifest_{appid}.acf");
    for lib in steam_library_folders(&steam_root) {
        let p = lib.join("steamapps").join(&manifest_name);
        let Ok(raw) = fs::read_to_string(&p) else {
            continue;
        };
        let tree = parse_vdf(&raw);
        let Some(app_state) = tree.get("AppState") else {
            continue;
        };
        let state_flags = app_state
            .get_str("StateFlags")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        if app_state.get_str("appid")!=Some(appid) || (state_flags & 4) == 0 || (state_flags & 1) != 0 {
            continue;
        }
        if let Some(dir_name) = app_state.get_str("installdir").map(str::trim).filter(|s| !s.is_empty()) {
            if !valid_install_leaf(dir_name){continue}
            let dir_pb=lib.join("steamapps/common").join(dir_name);
            if fs::read_dir(dir_pb).is_ok_and(|mut entries|entries.any(|e|e.is_ok())){return true}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_steam_download_manifest_detects_active_paused_and_skips_installed() {
        let steamapps = Path::new(r"D:\SteamLibrary\steamapps");

        let downloading_acf = r#"
        "AppState"
        {
            "appid" "367520"
            "name" "Hollow Knight"
            "StateFlags" "1026"
            "BytesDownloaded" "50"
            "BytesToDownload" "100"
            "installdir" "Hollow Knight"
        }"#;
        let dl = parse_steam_download_manifest(downloading_acf, steamapps)
            .expect("downloading manifest should match");
        assert_eq!(dl.appid, "367520");
        assert_eq!(dl.title, "Hollow Knight");
        assert!(!dl.paused);
        assert_eq!(dl.bytes_downloaded, 50);
        assert_eq!(dl.bytes_to_download, 100);

        let paused_acf = r#"
        "AppState"
        {
            "appid" "367520"
            "name" "Hollow Knight"
            "StateFlags" "514"
            "BytesDownloaded" "50"
            "BytesToDownload" "100"
        }"#;
        let paused =
            parse_steam_download_manifest(paused_acf, steamapps).expect("paused should match");
        assert!(paused.paused);

        let installed_acf = r#"
        "AppState"
        {
            "appid" "367520"
            "name" "Hollow Knight"
            "StateFlags" "4"
            "BytesDownloaded" "100"
            "BytesToDownload" "100"
        }"#;
        assert!(parse_steam_download_manifest(installed_acf, steamapps).is_none());
    }

    #[test]
    fn parse_steam_download_manifest_skips_tools_but_keeps_finishing_jobs() {
        let steamapps = Path::new(r"D:\SteamLibrary\steamapps");

        let redist_acf = r#"
        "AppState"
        {
            "appid" "228980"
            "name" "Steamworks Common Redistributables"
            "StateFlags" "1026"
            "BytesDownloaded" "10"
            "BytesToDownload" "100"
        }"#;
        assert!(parse_steam_download_manifest(redist_acf, steamapps).is_none());

        let finished_bytes_acf = r#"
        "AppState"
        {
            "appid" "367520"
            "name" "Hollow Knight"
            "StateFlags" "1028"
            "BytesDownloaded" "1000"
            "BytesToDownload" "1000"
        }"#;
        assert_eq!(parse_steam_download_manifest(finished_bytes_acf, steamapps).unwrap().phase, "Finishing");

        let stale_update_req_acf = r#"
        "AppState"
        {
            "appid" "367520"
            "name" "Hollow Knight"
            "StateFlags" "6"
            "BytesDownloaded" "0"
            "BytesToDownload" "500"
        }"#;
        assert!(parse_steam_download_manifest(stale_update_req_acf, steamapps).is_none());
    }

    #[test]
    fn parse_storage_requirement_bytes_handles_gb_and_mb() {
        assert_eq!(parse_storage_requirement_bytes("Memory: 2.5GB Hard Disk Space: 200MB Video Card: 128mb Video Memory"), Some(200 * 1024 * 1024));
        assert_eq!(parse_storage_requirement_bytes("Storage: 1,5GB available space"), Some(1536 * 1024 * 1024));
        assert_eq!(parse_storage_requirement_bytes("<strong>Memory:</strong> 2 GB RAM"), None);
        assert_eq!(parse_storage_requirement_bytes("<strong>Memory:</strong> 2 GB RAM<br><strong>Storage:</strong> 100 MB available space"), Some(100 * 1024 * 1024));
        assert_eq!(parse_storage_requirement_bytes("Memoria: 8 GB RAM. Spazio: 9 GB"), Some(9 * 1024 * 1024 * 1024));
        let html = "<ul><li><strong>OS:</strong> Windows 10</li><li><strong>Storage:</strong> 65 GB available space</li></ul>";
        assert_eq!(
            parse_storage_requirement_bytes(html),
            Some(65 * 1024 * 1024 * 1024)
        );
        let mb_html = "Requires 8 GB RAM and 750 MB hard drive space.";
        assert_eq!(
            parse_storage_requirement_bytes(mb_html),
            Some(750 * 1024 * 1024)
        );
    }

    #[test]
    fn parse_appinfo_v42_shard_extracts_game_and_skips_dlc() {
        let strs = ["appinfo", "common", "name", "type", "parent"];
        let mut st_bytes = Vec::new();
        for s in strs {
            st_bytes.extend_from_slice(s.as_bytes());
            st_bytes.push(0);
        }

        let make_entry = |name: &str, app_type: &str, with_parent: bool| -> Vec<u8> {
            let mut b = vec![0u8; 20]; // 20-byte SHA-1 prefix
            b.push(0x00); // map: appinfo
            b.extend_from_slice(&0u32.to_le_bytes());
            b.push(0x00); // map: common
            b.extend_from_slice(&1u32.to_le_bytes());
            b.push(0x01); // str: name
            b.extend_from_slice(&2u32.to_le_bytes());
            b.extend_from_slice(name.as_bytes());
            b.push(0);
            b.push(0x01); // str: type
            b.extend_from_slice(&3u32.to_le_bytes());
            b.extend_from_slice(app_type.as_bytes());
            b.push(0);
            if with_parent {
                b.push(0x02); // i32: parent
                b.extend_from_slice(&4u32.to_le_bytes());
                b.extend_from_slice(&620u32.to_le_bytes());
            }
            b.push(0x08); // end common
            b.push(0x08); // end appinfo
            b
        };

        let blob1 = make_entry("Portal 2", "Game", false);
        let blob2 = make_entry("Portal 2 DLC", "DLC", true);
        let mut data_sec = Vec::new();
        data_sec.extend_from_slice(&blob1);
        let off2 = data_sec.len() as u32;
        data_sec.extend_from_slice(&blob2);

        let app_count = 2u32;
        let entry_size = 80usize;
        let index_size = (app_count as usize * entry_size) as u32;
        let mut shard = Vec::new();
        shard.extend_from_slice(&0x0756_442Au32.to_le_bytes());
        shard.extend_from_slice(&1u32.to_le_bytes());
        shard.extend_from_slice(&0u64.to_le_bytes());
        shard.extend_from_slice(&app_count.to_le_bytes());
        shard.extend_from_slice(&index_size.to_le_bytes());
        shard.extend_from_slice(&(strs.len() as u32).to_le_bytes());
        shard.extend_from_slice(&(st_bytes.len() as u32).to_le_bytes());
        shard.extend_from_slice(&(data_sec.len() as u32).to_le_bytes());
        shard.extend_from_slice(&0u64.to_le_bytes());

        let mut e1 = vec![0u8; entry_size];
        e1[0..4].copy_from_slice(&620u32.to_le_bytes());
        e1[4..8].copy_from_slice(&0u32.to_le_bytes());
        e1[8..12].copy_from_slice(&(blob1.len() as u32).to_le_bytes());
        shard.extend_from_slice(&e1);

        let mut e2 = vec![0u8; entry_size];
        e2[0..4].copy_from_slice(&621u32.to_le_bytes());
        e2[4..8].copy_from_slice(&off2.to_le_bytes());
        e2[8..12].copy_from_slice(&(blob2.len() as u32).to_le_bytes());
        shard.extend_from_slice(&e2);

        shard.extend_from_slice(&st_bytes);
        shard.extend_from_slice(&data_sec);

        let mut parsed = HashMap::new();
        parse_appinfo_v42_shard(&shard, &mut parsed);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[&620].name, "Portal 2");
        assert!(parsed[&620].app_type.eq_ignore_ascii_case("game"));
        assert!(!parsed[&620].has_parent);
        assert!(parsed[&621].has_parent);
        assert_eq!(parsed[&621].parent_id,Some(620));

        let live_dir = Path::new(r"C:\Program Files (x86)\Steam\appcache\appinfo");
        if live_dir.is_dir() {
            let live = load_local_steam_appinfo(Path::new(r"C:\Program Files (x86)\Steam"));
            assert!(!live.is_empty(), "Expected live v42 appinfo shards to yield entries");
        }
    }
}

#[test]
fn ambiguous_profile_never_chooses_a_random_account(){
    let root=std::env::temp_dir().join(format!("m3-profile-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("config")).unwrap();
    let file=root.join("config/loginusers.vdf");
    fs::write(&file,r#""users" { "76561197960265729" { "MostRecent" "1" } "76561197960265730" { "MostRecent" "1" } }"#).unwrap();
    assert!(active_steam_user_id(&root).is_none());
    fs::write(&file,r#""users" { "76561197960265729" { "MostRecent" "0" } "76561197960265730" { "MostRecent" "1" } }"#).unwrap();
    assert_eq!(active_steam_user_id(&root).as_deref(),Some("2"));
    fs::remove_file(file).unwrap();
    fs::remove_dir(root.join("config")).unwrap();
    fs::remove_dir(root).unwrap();
}

#[cfg(test)]
mod missing_schema_tests {
    use super::*;

    #[test]
    fn online_player_and_schema_join_by_id_without_inventing_unlocks() {
        let mut summary = AchievementSummary::default();
        let players = serde_json::json!([
            {"apiname":"b","achieved":0}, {"apiname":"a","achieved":1,"unlocktime":23},
            {"apiname":"a","achieved":1}, {"apiname":"no_status"}
        ]);
        let defs = serde_json::json!([
            {"name":"a","displayName":"Sky","icon":"https://example.com/a.jpg"},
            {"name":"b","displayName":"Sea","icon":"https://example.com/b.jpg"},
            {"name":"c","displayName":"No player record"}
        ]);
        supplement_player_rows(&mut summary, players.as_array().unwrap(), defs.as_array().unwrap());
        assert_eq!((summary.total,summary.unlocked),(2,1));
        assert_eq!(summary.items[0].name,"Sea");
        assert_eq!(summary.items[1].unlock_time,23);
        assert_eq!(summary.items[1].icon_url.as_deref(),Some("https://example.com/a.jpg"));
    }

    #[test]
    fn community_player_records_can_supply_missing_art() {
        let xml = r#"<achievement closed="1"><apiname>id</apiname><name><![CDATA[Sky]]></name><iconClosed><![CDATA[https://example.com/1.jpg]]></iconClosed><unlockTimestamp>42</unlockTimestamp></achievement><achievement closed="0"><apiname>two</apiname></achievement>"#;
        let mut summary = AchievementSummary::default();
        supplement_community_rows(&mut summary, xml);
        apply_unlock_map(&mut summary, &parse_community_xml_unlocks(xml));
        assert_eq!((summary.total,summary.unlocked),(2,1));
        assert_eq!(summary.items[0].icon_url.as_deref(),Some("https://example.com/1.jpg"));
        assert_eq!(summary.items[0].unlock_time,42);
    }
}
