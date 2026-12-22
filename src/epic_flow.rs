//! Only user actions may start setup or open a game. On restart an unsent
//! request is still queued, and a previous handoff is never dispatched again.
use crate::{
    i18n::t,
    launcher,
    model::{Game, GameSource, Lang, PendingLauncherInstall as Pending},
    net,
    provider_core::ProviderId,
    providers::epic::{self, ResultState as Status, Work},
    state::{AppDialog, DialogAction, DialogKind, GameshelfApp, Message},
    storage,
};
use iced::Task;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Flow {
    serial: u64,
    checking: bool,
    checked: Option<std::time::Instant>,
    busy: Option<(String, Work)>,
    pub(crate) last: HashMap<String, Status>,
}
impl Flow {
    pub fn running(&self, id: &str) -> bool {
        self.busy.as_ref().is_some_and(|(current, _)| current == id)
    }
    pub fn running_label(&self, l: Lang) -> &'static str {
        match self.busy.as_ref().map(|(_, work)| work) {
            Some(Work::Setup) => t(
                l,
                "Checking WinGet and Epic setup. Watch for Windows prompts.",
                "Verifica di WinGet e installazione di Epic. Controlla gli avvisi di Windows.",
            ),
            _ => t(l, "Checking Epic…", "Verifica di Epic…"),
        }
    }
}

fn request(g: &Game) -> Pending {
    Pending {
        game_id: g.id.clone(),
        game_title: g.title.clone(),
        source: GameSource::Epic,
        appid: g.appid.clone(),
        requested_at: chrono::Utc::now().timestamp().max(0) as u64,
    }
}
fn matches_game(p: &Pending, g: &Game) -> bool {
    p.source == GameSource::Epic
        && g.source == GameSource::Epic
        && g.id == p.game_id
        && g.appid == p.appid
}

impl GameshelfApp {
    pub(crate) fn epic_prompt(&mut self, game: &Game, registered: bool) {
        let l = self.config.language;
        let action = |work| DialogAction::Epic(game.id.clone(), game.appid.clone(), work);
        let verified_issue = self.epic.last.get(&game.id) == Some(&Status::Unverified);
        let setup = !registered || verified_issue;
        let targeted = launcher::store_install_uri(
            game.source,
            game.appid.as_deref(),
            game.launch_args.as_deref(),
        )
        .is_some_and(|uri| uri.ends_with("?action=installer"));
        let lead = if verified_issue {
            Status::Unverified.label(l)
        } else if setup {
            t(
                l,
                "Install Epic Games Launcher and keep this game queued?",
                "Installare Epic Games Launcher e tenere il gioco in coda?",
            )
        } else if targeted {
            t(
                l,
                "Open Epic to install this game? If the installer does not appear, select the game in your Epic library.",
                "Aprire Epic per installare il gioco? Se non vedi la schermata di installazione, selezionalo nella libreria Epic.",
            )
        } else {
            t(
                l,
                "This game has no complete Epic link. Open the Epic library and select it there?",
                "Collegamento incompleto. Aprire la libreria Epic per selezionare il gioco?",
            )
        };
        let bullets = if setup {
            vec![
                (t(l,"Publisher","Editore").into(),"Epic Games Inc.  /  Microsoft WinGet".into()),
                (t(l,"Approval","Conferma").into(),t(l,"Windows may ask for permission. Complete setup and sign-in in Epic.","Windows potrebbe chiedere conferma. Completa installazione e accesso in Epic.").into()),
                (t(l,"Next","Poi").into(),t(l,"Return to Downloads and choose Continue. The game will wait for you.","Torna in Download e scegli Continua. Il gioco rimane in coda.").into()),
            ]
        } else {
            vec![(
                t(l, "Downloads", "Download").into(),
                t(
                    l,
                    "Epic manages progress and speed. Check installation here when it finishes.",
                    "Epic gestisce avanzamento e velocità. Verifica qui al termine.",
                )
                .into(),
            )]
        };
        self.open_dialog(AppDialog {
            kind: DialogKind::AmberWarning,
            eyebrow: "EPIC GAMES LAUNCHER".into(),
            title: game.title.clone(),
            lead: lead.into(),
            bullets,
            path_prefix: None,
            path_segments: vec![],
            extra_label: setup.then(|| t(l, "OFFICIAL SITE", "SITO UFFICIALE").into()),
            extra_action: setup.then(|| action(Work::Website)),
            primary_label: Some(
                if setup {
                    t(l, "INSTALL EPIC & QUEUE", "INSTALLA EPIC E ACCODA")
                } else {
                    t(l, "OPEN EPIC", "APRI EPIC")
                }
                .into(),
            ),
            primary_action: Some(action(if setup { Work::Setup } else { Work::Game })),
            cancel_label: t(l, "CANCEL", "ANNULLA").into(),
        });
    }

    pub(crate) fn open_epic(&mut self, game: &Game) -> Task<Message> {
        if self
            .config
            .ui
            .epic_handoffs
            .iter()
            .any(|p| matches_game(p, game) || game.appid.is_some() && game.appid == p.appid)
            || self
                .active_downloads
                .iter()
                .any(|r| r.provider == ProviderId::Epic && r.library_id() == game.id)
            || self.epic.running(&game.id)
        {
            return self.update(Message::OpenDownloads);
        }
        if !self.config.stores.epic || net::offline() {
            self.show_toast(t(
                self.config.language,
                "Enable Epic and online mode to continue.",
                "Attiva Epic e la modalità online per continuare.",
            ));
            return Task::none();
        }
        self.epic_prompt(
            game,
            launcher::is_store_launcher_installed(GameSource::Epic),
        );
        Task::none()
    }

    pub(crate) fn start_epic(
        &mut self,
        id: String,
        appid: Option<String>,
        work: Work,
    ) -> Task<Message> {
        let l = self.config.language;
        if net::offline() || !self.config.stores.epic {
            return Task::none();
        }
        if self.epic.busy.is_some() {
            self.show_toast(t(
                l,
                "An Epic action is already running.",
                "Operazione Epic già in corso.",
            ));
            return Task::none();
        }
        let Some(g) = self
            .games
            .iter()
            .find(|g| {
                g.id == id
                    && g.appid == appid
                    && g.source == GameSource::Epic
                    && g.installed == (work == Work::Remove)
            })
            .cloned()
        else {
            self.show_toast(t(
                l,
                "Library changed. Select the game again.",
                "Libreria cambiata. Seleziona di nuovo il gioco.",
            ));
            return Task::none();
        };
        if work != Work::Remove {
            let ui = &mut self.config.ui;
            if ui
                .epic_handoffs
                .iter()
                .any(|p| matches_game(p, &g) || g.appid.is_some() && p.appid == g.appid)
                || ui.pending_launcher_installs.iter().any(|p| {
                    p.source == GameSource::Epic
                        && p.game_id != id
                        && g.appid.is_some()
                        && p.appid == g.appid
                })
            {
                return Task::none();
            }
            if !ui
                .pending_launcher_installs
                .iter()
                .any(|p| matches_game(p, &g))
            {
                ui.pending_launcher_installs.push(request(&g));
                if storage::save_config(&self.config).is_err() {
                    self.config.ui.pending_launcher_installs.pop();
                    self.show_toast(t(
                        l,
                        "Cannot save the queue. Setup did not start.",
                        "Impossibile salvare la coda. Installazione non avviata.",
                    ));
                    return Task::none();
                }
            }
        }
        self.epic.last.remove(&id);
        self.epic.serial += 1;
        let token = self.epic.serial;
        self.epic.busy = Some((id, work));
        // The installer never needs account credentials, launch options or other providers.
        let cfg = crate::model::AppConfig {
            stores: self.config.stores.clone(),
            ..Default::default()
        };
        let task = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || epic::perform(work, &g, &cfg))
                    .await
                    .unwrap_or(Status::Interrupted)
            },
            move |status| Message::EpicFinished(token, status),
        );
        if work == Work::Remove {
            return task;
        }
        Task::batch([self.update(Message::OpenDownloads), task])
    }

    pub(crate) fn finish_epic(&mut self, token: u64, result: Status) -> Task<Message> {
        if token != self.epic.serial {
            return Task::none();
        }
        let Some((id, work)) = self.epic.busy.take() else {
            return Task::none();
        };
        let l = self.config.language;
        self.show_toast(result.label(l));
        if work == Work::Remove {
            return Task::none();
        }
        let Some(pending) = self
            .config
            .ui
            .pending_launcher_installs
            .iter()
            .find(|p| p.source == GameSource::Epic && p.game_id == id)
            .cloned()
        else {
            return Task::none();
        };
        if result == Status::Installed {
            return self.update(Message::RescanLibrary);
        }
        if work == Work::Game && matches!(result, Status::Handoff | Status::Library) {
            self.config
                .ui
                .pending_launcher_installs
                .retain(|p| p != &pending);
            self.config.ui.epic_handoffs.push(pending.clone());
            self.restore_epic_cards();
            if storage::save_config(&self.config).is_err() {
                self.show_toast(t(
                    l,
                    "Epic opened. Could not save the handoff. Check Epic before retrying.",
                    "Epic aperto. Salvataggio non riuscito. Controlla Epic prima di riprovare.",
                ));
            }
        } else {
            self.epic.last.insert(id.clone(), result);
            // Offer a manual path immediately without launching a browser, retrying
            // setup, or displacing a different dialog while the worker was busy.
            if matches!(
                result,
                Status::NoWinget
                    | Status::Denied
                    | Status::Interrupted
                    | Status::Unverified
                    | Status::Integrity
                    | Status::TimedOut
            ) && self.active_dialog.is_none()
                && matches!(self.active_modal, crate::model::ActiveModal::Downloads)
            {
                self.open_dialog(AppDialog {
                    kind: DialogKind::AmberWarning,
                    eyebrow: "EPIC GAMES LAUNCHER".into(),
                    title: pending.game_title,
                    lead: result.label(l).into(),
                    bullets: vec![(
                        t(l, "Manual setup", "Installazione manuale").into(),
                        "store.epicgames.com/download".into(),
                    )],
                    path_prefix: None,
                    path_segments: vec![],
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(t(l, "OFFICIAL SITE", "SITO UFFICIALE").into()),
                    primary_action: Some(DialogAction::Epic(id, pending.appid, Work::Website)),
                    cancel_label: t(l, "CLOSE", "CHIUDI").into(),
                });
            }
        }
        Task::none()
    }

    pub(crate) fn restore_epic_cards(&mut self) {
        for p in &self.config.ui.epic_handoffs {
            let product = p
                .appid
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&p.game_id);
            if p.source != GameSource::Epic
                || (p.game_id != format!("epic-{product}")
                    && !p.game_id.starts_with("manual-owned-epic-"))
                || self
                    .active_downloads
                    .iter()
                    .any(|r| r.provider == ProviderId::Epic && r.appid == product)
            {
                continue;
            }
            self.active_downloads.push(crate::model::DownloadSnapshot {
                game_id: p.game_id.clone(),
                appid: product.to_owned(),
                title: p.game_title.clone(),
                provider: ProviderId::Epic,
                phase: "Handoff".into(),
                capabilities: crate::providers::capabilities(GameSource::Epic, !net::offline()),
                ..Default::default()
            });
        }
    }

    // Share the existing Downloads tick. No Epic service, startup task or
    // periodic work for setup, after closing Downloads or for an idle library.
    pub(crate) fn observe_epic(&mut self) -> Task<Message> {
        use crate::model::ActiveModal;
        if self.sleeping
            || !matches!(self.active_modal, ActiveModal::Downloads)
            || !self.config.stores.epic
            || self.config.ui.epic_handoffs.is_empty()
            || self.epic.checking
            || self.epic.busy.is_some()
            || self.epic.checked.is_some_and(|t| t.elapsed().as_secs() < 2)
        {
            return Task::none();
        }
        let targets: Vec<_> = self
            .config
            .ui
            .epic_handoffs
            .iter()
            .filter_map(|p| p.appid.clone())
            .collect();
        if targets.is_empty() {
            return Task::none();
        }
        self.epic.checking = true;
        self.epic.checked = Some(std::time::Instant::now());
        let token = self.epic.serial;
        let stores = self.config.stores.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let state = crate::scanners::stores::epic_status(&stores);
                    targets
                        .into_iter()
                        .filter_map(|id| {
                            if state.games.iter().any(|g| g.appid.as_ref() == Some(&id)) {
                                Some((id, true))
                            } else if state.incomplete.contains(&id) {
                                Some((id, false))
                            } else {
                                None
                            }
                        })
                        .collect()
                })
                .await
                .unwrap_or_default()
            },
            move |rows| Message::EpicObserved(token, rows),
        )
    }

    pub(crate) fn apply_epic_observation(
        &mut self,
        token: u64,
        rows: Vec<(String, bool)>,
    ) -> Task<Message> {
        if !self.epic.checking {
            return Task::none();
        }
        self.epic.checking = false;
        if token != self.epic.serial
            || !self.config.stores.epic
            || self.sleeping
            || !matches!(self.active_modal, crate::model::ActiveModal::Downloads)
        {
            return Task::none();
        }
        let mut refresh = false;
        for row in self.active_downloads.iter_mut().filter(|r| {
            r.provider == ProviderId::Epic
                && matches!(r.phase.as_str(), "Handoff" | "EpicInstalling")
        }) {
            let state = rows
                .iter()
                .find(|(id, _)| *id == row.appid)
                .map(|(_, ready)| *ready);
            match state {
                Some(true) => refresh = true,
                Some(false) => row.phase = "EpicInstalling".into(),
                None if row.phase == "EpicInstalling" => row.phase = "Handoff".into(),
                _ => {}
            }
        }
        if refresh
            && !self
                .settings_busy
                .contains_key(&crate::state::SettingsActionId::RescanLibrary)
        {
            return self.update(Message::RescanLibrary);
        }
        Task::none()
    }

    pub(crate) fn reconcile_epic_cards(&mut self) {
        use crate::model::CompletedDownload;
        self.completed_downloads.retain(|d| {
            d.source != GameSource::Epic
                || self
                    .games
                    .iter()
                    .any(|g| g.source == GameSource::Epic && g.id == d.game_id && g.installed)
        });
        self.active_downloads.retain(|r| {
            if r.provider != ProviderId::Epic {
                return true;
            }
            let Some(g) = self.games.iter().find(|g| {
                g.source == GameSource::Epic
                    && g.installed
                    && (g.id == r.game_id || g.appid.as_ref() == Some(&r.appid))
            }) else {
                return true;
            };
            if !self.completed_downloads.iter().any(|c| c.game_id == g.id) {
                self.completed_downloads.insert(
                    0,
                    CompletedDownload {
                        source: GameSource::Epic,
                        title: g.title.clone(),
                        game_id: g.id.clone(),
                        transferred: None,
                        peak_bps: None,
                    },
                );
                self.completed_downloads.truncate(10);
            }
            false
        });
        let ui = &mut self.config.ui;
        let len = ui.pending_launcher_installs.len() + ui.epic_handoffs.len();
        let keep = |p: &Pending| {
            !self.games.iter().any(|g| {
                g.installed
                    && p.source == GameSource::Epic
                    && g.source == GameSource::Epic
                    && (matches_game(p, g) || p.appid.is_some() && p.appid == g.appid)
            })
        };
        ui.pending_launcher_installs.retain(keep);
        ui.epic_handoffs.retain(keep);
        if len != ui.pending_launcher_installs.len() + ui.epic_handoffs.len() {
            let _ = storage::save_config(&self.config);
        }
        self.restore_epic_cards();
    }
}

#[cfg(test)]
mod tests;
