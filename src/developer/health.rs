use crate::{
    launcher,
    model::{GameSource as S, SteamConfig},
    provider_core::{ProviderId, Scope, Support},
    providers,
    scanners::steam,
};

#[derive(Debug, Clone)]
pub struct Check {
    pub source: S,
    pub version: String,
    pub found: Option<bool>,
    pub connected: bool,
    pub enabled: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Available,
    Limited,
    Unavailable,
    Unknown,
    Untested,
}
pub fn version(raw: &str) -> String {
    let s = raw.trim();
    if s.len() <= 24
        && s.split('.').all(|part| {
            !part.is_empty() && part.len() <= 10 && part.bytes().all(|b| b.is_ascii_digit())
        })
    {
        s.to_owned()
    } else {
        "?".to_owned()
    }
}
fn steam_build(root: &std::path::Path) -> String {
    for name in ["steam_client_win32.manifest", "steam_client_win64.manifest"] {
        let path = root.join("package").join(name);
        if !path.metadata().is_ok_and(|m| m.len() < 2 * 1024 * 1024) {
            continue;
        }
        if let Ok(data) = std::fs::read_to_string(path) {
            for line in data.lines().take(80) {
                let mut parts = line.split('"').skip(1).step_by(2);
                if parts
                    .next()
                    .is_some_and(|k| k.eq_ignore_ascii_case("version"))
                {
                    return version(parts.next().unwrap_or_default());
                }
            }
        }
    }
    "?".into()
}
pub fn inspect(cfg: SteamConfig, stores: crate::model::StoresConfig) -> Vec<Check> {
    let root = steam::resolve_steam_path(&cfg);
    [
        (S::Steam, cfg.enabled),
        (S::Epic, stores.epic),
        (S::Gog, stores.gog),
        (S::Ubisoft, stores.ubisoft),
        (S::Ea, stores.ea),
        (S::Xbox, stores.xbox),
        (S::Custom, true),
        (S::Emulator, true),
        (S::Minecraft, stores.minecraft),
        (S::Rockstar, stores.rockstar),
        (S::BattleNet, stores.battlenet),
        (S::Riot, stores.riot),
        (S::HoyoPlay, stores.hoyoplay),
        (S::Itch, stores.itch),
    ]
    .into_iter()
    .map(|(source, enabled)| {
        let mut build = "?".to_owned();
        let mut connected = false;
        let found = match source {
            S::Steam => {
                if let Some(path) = &root {
                    build = steam_build(path);
                    connected = crate::platform::windows::desktop_active(path)
                }
                Some(root.as_ref().is_some_and(|p| p.join("steam.exe").is_file()))
            }
            S::Epic => Some(crate::platform::epic::verified_launcher()),
            S::Gog | S::Ubisoft | S::Ea | S::Xbox => {
                Some(launcher::is_store_launcher_installed(source))
            }
            _ => None,
        };
        Check {
            source,
            version: build,
            found,
            connected,
            enabled,
        }
    })
    .collect()
}
impl Check {
    pub fn provider(&self) -> ProviderId {
        self.source.into()
    }
    pub fn states(&self, local: usize, live: bool, speed: bool) -> [State; 8] {
        use State::*;
        let online = self.enabled && !crate::net::offline();
        let c = providers::capabilities(self.source, online);
        let detected = match self.found {
            Some(true) => Available,
            Some(false) => Unavailable,
            None if local > 0 => Available,
            None => Unknown,
        };
        let action = |s| match s {
            Support::Unavailable => Unavailable,
            _ if self.found == Some(false) => Unavailable,
            Support::Handoff => Limited,
            _ if self.source == S::Steam && !self.connected => Limited,
            _ => Untested,
        };
        let observed = |evidence| {
            if !c.progress || self.found == Some(false) {
                Unavailable
            } else if evidence {
                Available
            } else if !self.connected {
                Limited
            } else {
                Untested
            }
        };
        [
            detected,
            if !self.enabled {
                Unavailable
            } else if local > 0 {
                Untested
            } else {
                Unknown
            },
            action(c.install),
            observed(live),
            observed(speed),
            if c.pause_resume == Scope::Provider && self.connected {
                Limited
            } else {
                Unavailable
            },
            action(c.remove),
            action(c.update),
        ]
    }
}
