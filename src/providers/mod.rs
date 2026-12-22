//! Compiled-in adapters. The download manager owns identity, freshness and the
//! session queue. Adapters only observe their own source and report dispatch.
pub mod steam;
pub mod epic;
use crate::{
    downloads::{Manager, Sample},
    launcher::{self, LaunchUpdate},
    model::{AppConfig, Game, GameSource, SteamConfig},
    platform::windows,
    provider_core::*,
};
use std::time::Instant;

impl From<GameSource> for ProviderId {
    fn from(s: GameSource) -> Self {
        match s {
            GameSource::Steam => Self::Steam,
            GameSource::Epic => Self::Epic,
            GameSource::Gog => Self::Gog,
            GameSource::Ea => Self::Ea,
            GameSource::Ubisoft => Self::Ubisoft,
            GameSource::Xbox => Self::Xbox,
            GameSource::Rockstar => Self::Rockstar,
            GameSource::BattleNet => Self::BattleNet,
            GameSource::Minecraft => Self::Minecraft,
            GameSource::Riot => Self::Riot,
            GameSource::HoyoPlay => Self::HoyoPlay,
            GameSource::Itch => Self::Itch,
            GameSource::Custom => Self::Local,
            GameSource::Emulator => Self::Emulator,
        }
    }
}

pub fn application(g: &Game) -> ApplicationId {
    let product = match g.source {
        GameSource::Custom | GameSource::Emulator => &g.id,
        _ => g
            .appid
            .as_ref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&g.id),
    };
    ApplicationId {
        provider: g.source.into(),
        product: product.clone(),
        edition: if g.source == GameSource::Emulator {
            g.shelf_id.clone()
        } else {
            String::new()
        },
    }
}

pub fn evidence(game: &Game) -> Evidence {
    match (game.source, game.installed) {
        (GameSource::Emulator, true) => Evidence::FileDetected,
        (_, true) => Evidence::Installed,
        (GameSource::Custom | GameSource::Emulator, false) if game.exe_path.is_some() => {
            Evidence::MissingPath
        }
        (_, false) if game.install_dir.is_some() => Evidence::Unknown,
        (_, false) => Evidence::Known,
    }
}

pub fn status_text(game: &Game, lang: crate::model::Lang) -> &'static str {
    use crate::i18n::t;
    match evidence(game) {
        Evidence::Installed => t(lang, "Installed", "Installato"),
        Evidence::MissingPath if game.source == GameSource::Custom => t(
            lang,
            "File missing - locate executable",
            "File mancante - scegli eseguibile",
        ),
        Evidence::MissingPath => t(
            lang,
            "Check ROM and emulator paths",
            "Controlla i percorsi di ROM ed emulatore",
        ),
        Evidence::FileDetected => t(lang, "ROM found", "ROM trovata"),
        Evidence::Unknown => t(
            lang,
            "Installation unverified",
            "Installazione non verificata",
        ),
        Evidence::Known => t(
            lang,
            "In library - not installed",
            "In libreria - non installato",
        ),
    }
}

pub fn capabilities(source: GameSource, online: bool) -> Capabilities {
    use Support::*;
    let mut c = Capabilities {
        discover: true,
        launch: Direct,
        observe_process: matches!(
            source,
            GameSource::Custom
                | GameSource::Emulator
                | GameSource::Epic
                | GameSource::Gog
                | GameSource::Steam
        ),
        ..Default::default()
    };
    if online {
        match source {
            GameSource::Steam => {
                c.install = Direct;
                c.remove = Direct;
                c.progress = true;
                c.pause_resume = Scope::Provider;
                c.manage = Handoff;
            }
            GameSource::Epic | GameSource::Gog => {
                c.install = Handoff;
                c.remove = Handoff;
                if source==GameSource::Epic {c.manage=Handoff;}
            }
            GameSource::Ubisoft | GameSource::Ea | GameSource::Xbox => c.install = Handoff,
            _ => {}
        }
    }
    c
}

pub fn for_game(game: &Game) -> Capabilities {
    let mut c = capabilities(game.source, !crate::net::offline());
    if !game.installed {
        c.remove = Support::Unavailable;
        c.launch = Support::Unavailable;
    } else {
        c.install = Support::Unavailable;
        if game.source != GameSource::Steam
            && game.source != GameSource::Ubisoft
            && game.exe_path.as_deref().is_none_or(|p| p.trim().is_empty())
        {
            c.launch = Support::Unavailable;
        }
    }
    c
}

pub enum Command<'a> {
    Install {
        id: &'a str,
        library: &'a str,
        background: bool,
    },
    PauseQueue(bool),
    Manage,
    Handoff {
        game: &'a Game,
        desktop: bool,
        start: bool,
    },
    Remove {
        game: &'a Game,
        config: &'a AppConfig,
    },
    Launch {
        game: &'a Game,
        config: &'a AppConfig,
        emit: &'a mut dyn FnMut(LaunchUpdate),
    },
}

pub trait Provider {
    fn id(&self) -> ProviderId;
    fn capabilities(&self) -> Capabilities;
    fn dispatch(&self, command: Command<'_>) -> Result<Outcome, String>;
    fn observe(&self, _query: bool) -> Sample {
        Sample::default()
    }
    fn reconcile(
        &self,
        manager: &mut Manager,
        sample: Sample,
        old: &[DownloadSnapshot],
        now: Instant,
    ) -> (Vec<DownloadSnapshot>, Vec<DownloadSnapshot>) {
        manager.reconcile_provider(self.id(), self.capabilities(), sample, old, now)
    }
}

pub struct Desktop<'a>(pub &'a SteamConfig);
impl Desktop<'_> {
    pub fn connected(&self) -> bool {
        self.0.enabled
            && !crate::net::offline()
            && crate::scanners::steam::resolve_steam_path(self.0)
                .is_some_and(|root| windows::desktop_active(&root))
    }
}
impl Provider for Desktop<'_> {
    fn id(&self) -> ProviderId {
        ProviderId::Steam
    }
    fn capabilities(&self) -> Capabilities {
        capabilities(GameSource::Steam, self.0.enabled && !crate::net::offline())
    }
    fn observe(&self, query: bool) -> Sample {
        if self.capabilities().progress {
            steam::scan(self.0, query)
        } else {
            Sample::default()
        }
    }
    fn dispatch(&self, command: Command<'_>) -> Result<Outcome, String> {
        let c = self.capabilities();
        let accepted = match command {
            Command::Install {
                id,
                library,
                background,
            } if c.install == Support::Direct && crate::downloads::valid_id(id) => {
                if !background {
                    return Ok(
                        if windows::steam_protocol(&format!("steam://install/{id}")) {
                            Outcome::HandedOff
                        } else {
                            Outcome::Failed
                        },
                    );
                }
                windows::request_steam_background(self.0, id, library)
            }
            Command::PauseQueue(pause) if c.pause_resume == Scope::Provider => {
                crate::scanners::steam::resolve_steam_path(self.0).is_some_and(|root| {
                    windows::desktop_active(&root)
                        && windows::send_steam_command(
                            &root,
                            &["+app_download_enable", if pause { "0" } else { "1" }],
                            false,
                        )
                })
            }
            Command::Manage if c.manage == Support::Handoff => {
                return Ok(if windows::steam_protocol("steam://open/downloads") {
                    Outcome::HandedOff
                } else {
                    Outcome::Failed
                })
            }
            Command::Remove { game, config }
                if game.source == GameSource::Steam
                    && game.installed
                    && c.remove == Support::Direct =>
            {
                launcher::uninstall_game_blocking(game, config)?;
                true
            }
            Command::Launch { game, config, emit }
                if game.source == GameSource::Steam && game.installed =>
            {
                launcher::launch_installed(game, config, emit);
                true
            }
            _ => return Ok(Outcome::Unavailable),
        };
        Ok(if accepted {
            Outcome::Accepted
        } else {
            Outcome::Failed
        })
    }
}

/// A registered executable has no implicit installer, updater or removal rights.
/// Store adapters with a registered protocol may also offer an explicit handoff.
pub struct Registered(pub GameSource);
impl Provider for Registered {
    fn id(&self) -> ProviderId {
        self.0.into()
    }
    fn capabilities(&self) -> Capabilities {
        if self.0 == GameSource::Steam {
            return Capabilities::default();
        }
        capabilities(self.0, !crate::net::offline())
    }
    fn dispatch(&self, command: Command<'_>) -> Result<Outcome, String> {
        let c = self.capabilities();
        match command {
            Command::Launch { game, config, emit }
                if game.source == self.0 && game.installed && c.launch == Support::Direct =>
            {
                launcher::launch_installed(game, config, emit);
                Ok(Outcome::Accepted)
            }
            Command::Handoff {
                game,
                desktop,
                start,
            } if game.source == self.0 && !game.installed && c.install == Support::Handoff => {
                launcher::execute_install_game(game, desktop, start)?;
                Ok(Outcome::HandedOff)
            }
            Command::Manage if self.0==GameSource::Epic && c.manage==Support::Handoff => {
                Ok(if launcher::open_removal_ui(self.0) {Outcome::HandedOff} else {Outcome::Failed})
            }
            Command::Remove { game, .. }
                if game.source == self.0 && game.installed && c.remove == Support::Handoff =>
            {
                if launcher::open_removal_ui(game.source) {
                    Ok(Outcome::HandedOff)
                } else {
                    Err("Cannot open removal screen.".into())
                }
            }
            _ => Ok(Outcome::Unavailable),
        }
    }
}
pub fn dispatch(
    source: GameSource,
    cfg: &SteamConfig,
    command: Command<'_>,
) -> Result<Outcome, String> {
    let outcome = match source {
        GameSource::Steam => Desktop(cfg).dispatch(command),
        _ => Registered(source).dispatch(command),
    }?;
    if outcome.sent() {
        Ok(outcome)
    } else {
        Err("This action is unavailable for this provider.".into())
    }
}

#[cfg(any(test,feature="developer"))]
pub(crate) mod tests;
