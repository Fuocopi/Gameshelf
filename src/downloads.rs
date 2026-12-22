//! Shared download reconciliation and controller actions. Steam reservations
//! are deliberately separate from observed transfers and scoped to the current session.
use crate::model::DownloadSnapshot as Row;
use crate::provider_core::{JobKey, Meter, ProviderId, Scope, Support};
#[cfg(all(feature = "developer", not(test)))]
use crate::providers::steam::apply_status;
use crate::providers::{self, Command, Provider};
#[cfg(test)]
use crate::{model::SteamConfig, providers::steam::*};
use chrono::Local;
#[cfg(any(test, feature = "developer"))]
use chrono::TimeZone;
#[cfg(test)]
use std::fs;
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PauseAll,
    ResumeAll,
    Pause,
    Resume,
    Cancel,
    First,
    Manage,
    Wizard,
    Check,
    Dismiss,
}
pub fn actions(row: &Row) -> Vec<Action> {
    use Action::*;
    // Waiting jobs belong to Gameshelf. Only *explicit* queue-wide operations
    // are offered on external desktop downloads.
    if matches!(row.phase.as_str(), "Handoff" | "EpicInstalling") {
        if row.provider == ProviderId::Epic && !row.game_id.is_empty() {
            return if row.capabilities.manage == Support::Handoff {vec![Check, Manage, Dismiss]} else {vec![Check, Dismiss]};
        }
        return vec![Dismiss];
    }
    if row.provider != ProviderId::Steam {
        return Vec::new();
    }
    let mut result = match row.phase.as_str() {
        "Scheduled" => vec![Pause, First, Cancel],
        "Held" => vec![Resume, Cancel],
        "Unconfirmed" => vec![Wizard, Dismiss],
        "Missing" | "Failed" => vec![Manage, Dismiss],
        "Downloading" | "Started" => vec![PauseAll, Manage],
        "Paused" => vec![ResumeAll, Manage],
        _ => vec![Manage],
    };
    result.retain(|a| match a {
        PauseAll | ResumeAll => row.capabilities.pause_resume == Scope::Provider,
        Manage => row.capabilities.manage != Support::Unavailable,
        Wizard => row.capabilities.install != Support::Unavailable,
        _ => true,
    });
    result
}
pub fn card_actions(row: &Row) -> Vec<Action> {
    actions(row)
        .into_iter()
        .filter(|a| !matches!(a, Action::PauseAll | Action::ResumeAll))
        .collect()
}
pub fn steam_queue_action(rows: &[Row]) -> Option<(JobKey, Action)> {
    rows.iter().find_map(|r| {
        if r.provider != ProviderId::Steam {
            return None;
        }
        actions(r)
            .into_iter()
            .find(|a| matches!(a, Action::PauseAll | Action::ResumeAll))
            .map(|act| (r.job(), act))
    })
}
pub fn percent(done: u64, total: u64) -> String {
    let tenths = (done.min(total) as u128 * 1000) / total.max(1) as u128;
    if tenths == 1000 {
        "100".into()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

pub fn valid_id(s: &str) -> bool {
    s.parse::<u32>().is_ok_and(|v| v != 0 && v.to_string() == s)
}
#[derive(Clone, Debug, Default)]
pub struct Sample {
    pub rows: Vec<Row>,
    pub(crate) queried_at: Option<Instant>,
    pub(crate) observed_at: Option<Instant>,
    pub(crate) started_at: Option<Instant>,
    pub ready: HashMap<String, String>,
    pub(crate) transfers: HashMap<String, u64>,
    pub(crate) recent: Vec<(i64, String)>,
    pub removed: HashSet<String>,
    pub rate: Option<(u64, u64)>, // Steam client-wide B/s and age in seconds
}
#[derive(Clone, Debug)]
pub struct Request {
    pub title: String,
    pub root: String,
    pub desktop: bool,
    pub start: bool,
    pub since: Instant,
}
#[derive(Default)]
pub struct Manager {
    pub scanning: bool,
    last_query: Option<Instant>,
    misses: u8,
    last_control: Option<Instant>,
    pub requests: HashMap<String, Request>,
    waiting: Vec<(String, bool)>, // desktop requests still held by this session
    pub client_rate: Option<(u64, u64)>,
    meters: HashMap<JobKey, Meter>,
    generations: HashMap<String, u64>,
    next_generation: u64,
}
impl Manager {
    fn reserve_generation(&mut self, id: &str) -> u64 {
        self.next_generation = self.next_generation.saturating_add(1);
        self.generations.insert(id.to_owned(), self.next_generation);
        self.next_generation
    }
    fn pending(&self, id: &str, rows: &[Row]) -> bool {
        self.requests.contains_key(id)
            || rows
                .iter()
                .any(|r| r.provider == ProviderId::Steam && r.appid == id)
    }

    fn edit_waiting(&mut self, id: &str, action: Action) {
        let Some(pos) = self.waiting.iter().position(|(key, _)| key == id) else {
            return;
        };
        match action {
            Action::First => self.waiting[..=pos].rotate_right(1),
            Action::Pause | Action::Resume => self.waiting[pos].1 = action == Action::Pause,
            Action::Cancel => {
                self.waiting.remove(pos);
                self.requests.remove(id);
            }
            _ => {}
        }
    }

    fn next_desktop(&mut self, rows: &[Row]) -> Option<(String, Request)> {
        if rows.iter().any(|r| {
            r.provider == ProviderId::Steam && !matches!(r.phase.as_str(), "Scheduled" | "Held")
        }) {
            return None;
        }
        let pos = self.waiting.iter().position(|(_, held)| !*held)?;
        let (id, _) = self.waiting.remove(pos);
        self.requests.get(&id).cloned().map(|req| (id, req))
    }

    #[cfg(any(test, feature = "developer"))]
    pub fn reconcile(&mut self, sample: Sample, old: &[Row], now: Instant) -> (Vec<Row>, Vec<Row>) {
        self.reconcile_provider(
            ProviderId::Steam,
            providers::capabilities(GameSource::Steam, true),
            sample,
            old,
            now,
        )
    }
    pub fn reconcile_provider(
        &mut self,
        provider: ProviderId,
        capabilities: crate::provider_core::Capabilities,
        mut sample: Sample,
        old: &[Row],
        now: Instant,
    ) -> (Vec<Row>, Vec<Row>) {
        // A provider can only replace its own rows. Each source supplies a
        // complete batch. Never let a corrupt source clear a different queue.
        let (previous, others): (Vec<_>, Vec<_>) =
            old.iter().cloned().partition(|r| r.provider == provider);
        let observed_at = sample.observed_at.unwrap_or(now).min(now);
        let (mut rows, done) = if provider == ProviderId::Steam {
            for r in &mut sample.rows {
                r.provider = provider;
            }
            let (mut rows, done) = self.reconcile_steam(sample, &previous, now);
            for r in &mut rows {
                r.generation = self.generations.get(&r.appid).copied().unwrap_or_default();
            }
            self.generations.retain(|id, _| {
                self.requests.contains_key(id) || rows.iter().any(|r| &r.appid == id)
            });
            (rows, done)
        } else {
            let mut latest = HashMap::new();
            let mut rows: Vec<Row> = Vec::new();
            for mut row in sample.rows {
                if row.appid.trim().is_empty() {
                    continue;
                }
                row.provider = provider;
                let key = row.job();
                let slot = *latest.entry(key.installation.clone()).or_insert(rows.len());
                let prior = rows.get(slot).or_else(|| {
                    previous
                        .iter()
                        .find(|r| r.job().installation == key.installation)
                });
                if let Some(prior) = prior {
                    if prior.generation > key.generation
                        || (prior.generation == key.generation
                            && prior.live_at.zip(row.live_at).is_some_and(|(a, b)| b < a))
                    {
                        row = prior.clone();
                    }
                }
                if !capabilities.progress {
                    row = Row {
                        phase: "Handoff".into(),
                        provider,
                        appid: row.appid,
                        game_id: row.game_id,
                        title: row.title,
                        profile: row.profile,
                        edition: row.edition,
                        library: row.library,
                        generation: row.generation,
                        cover_path: row.cover_path,
                        ..Default::default()
                    };
                }
                if slot == rows.len() {
                    rows.push(row)
                } else {
                    rows[slot] = row
                }
            }
            (rows, Vec::new())
        };
        self.meters.retain(|key, _| {
            key.installation.application.provider != provider
                || rows.iter().any(|r| r.job() == *key)
        });
        for row in &mut rows {
            row.capabilities = capabilities;
            if row.phase == "Handoff" {
                self.meters.remove(&row.job());
            } else {
                self.meters
                    .entry(row.job())
                    .or_default()
                    .observe(row, observed_at);
            }
        }
        rows.extend(others);
        (rows, done)
    }

    fn reconcile_steam(
        &mut self,
        mut sample: Sample,
        old: &[Row],
        now: Instant,
    ) -> (Vec<Row>, Vec<Row>) {
        // An in-flight scan may have begun before a new install was issued.
        // Discard those observations just for that title.
        if let Some(started) = sample.started_at {
            for (id, req) in &self.requests {
                if started < req.since {
                    sample.rows.retain(|r| &r.appid != id);
                    sample.ready.remove(id);
                    sample.removed.remove(id);
                }
            }
        }
        self.client_rate = sample.rate.filter(|(_, age)| *age < 3);
        let mut rows: Vec<Row> = Vec::new();
        let mut completed = vec![];
        for row in sample.rows.drain(..) {
            if !rows.iter().any(|d| d.appid == row.appid) {
                rows.push(row);
            }
        }
        // An external Steam install takes precedence over a local reservation.
        self.waiting.retain(|(id, _)| {
            !sample.ready.contains_key(id) && !rows.iter().any(|r| r.appid == *id)
        });
        for (id, held) in &self.waiting {
            if let Some(req) = self.requests.get(id) {
                rows.push(Row {
                    appid: id.clone(),
                    title: req.title.clone(),
                    paused: *held,
                    phase: if *held { "Held" } else { "Scheduled" }.into(),
                    ..Default::default()
                });
            }
        }
        for prev in old {
            if matches!(prev.phase.as_str(), "Scheduled" | "Held") {
                continue;
            }
            if rows.iter().any(|r| r.appid == prev.appid) {
                continue;
            }
            if let Some(library) = sample.ready.get(&prev.appid) {
                if prev.library.is_empty() || prev.library.eq_ignore_ascii_case(library) {
                    completed.push(prev.clone());
                    continue;
                }
            }
            if !matches!(prev.phase.as_str(), "Awaiting" | "Unconfirmed") {
                if sample.removed.contains(&prev.appid) {
                    self.requests.remove(&prev.appid);
                } else {
                    rows.push(Row {
                        phase: "Missing".into(),
                        paused: false,
                        ..prev.clone()
                    });
                }
            }
        }
        for (id, req) in &self.requests {
            if rows.iter().chain(&completed).any(|r| &r.appid == id) {
                continue;
            }
            let row = Row {
                appid: id.clone(),
                title: req.title.clone(),
                ..Default::default()
            };
            if sample.ready.contains_key(id) {
                completed.push(row);
                continue;
            }
            let phase = if now.saturating_duration_since(req.since) < Duration::from_secs(30) {
                "Awaiting"
            } else {
                "Unconfirmed"
            };
            rows.push(Row {
                phase: phase.into(),
                ..row
            });
        }
        for row in &mut rows {
            // Reject delayed console replies before touching the meter. Keep the
            // original observation identity. Its age progresses monotonically.
            if let Some(prev) = old.iter().find(|r| {
                r.appid == row.appid
                    && r.library == row.library
                    && r.target_build == row.target_build
                    && row.live_at.zip(r.live_at).is_some_and(|(t, last)| t < last)
            }) {
                *row = prev.clone();
                continue;
            }
            if let Some(prev) = old.iter().find(|r| {
                r.appid == row.appid
                    && r.library == row.library
                    && r.target_build == row.target_build
                    && r.live_at.is_some_and(|stamp| {
                        // A just-written ACF can still contain the initial
                        // zero while the last full block is already staging.
                        let lag = Local::now().timestamp().saturating_sub(stamp);
                        row.age_secs.is_some_and(|age| lag <= age as i64)
                            || ((0..=4).contains(&lag)
                                && row.bytes_to_download == r.bytes_to_download)
                    })
                    && !matches!(row.phase.as_str(), "Failed" | "Queued" | "Missing")
                    && row.live_at.is_none()
                    && !row.paused
                    && r.bytes_downloaded >= row.bytes_downloaded
            }) {
                // Missing samples cannot rewind progress or keep an ETA alive.
                row.bytes_downloaded = prev.bytes_downloaded;
                row.bytes_to_download = prev.bytes_to_download;
                row.live_at = prev.live_at;
                row.age_secs = prev
                    .live_at
                    .map(|stamp| Local::now().timestamp().saturating_sub(stamp).max(0) as u64);
                row.staged = prev.staged.or(row.staged);
                if row.bytes_downloaded == row.bytes_to_download && row.phase == "Downloading" {
                    row.phase = "Finishing".into();
                }
            }
        }
        (rows, completed)
    }
}

use crate::{
    i18n, launcher,
    model::{ActiveModal, CompletedDownload, GameSource},
    state::{GameshelfApp, Message},
};
use iced::Task;

impl GameshelfApp {
    pub(crate) fn record_handoff(&mut self, game: &crate::model::Game) {
        let adapter = providers::Registered(game.source);
        if adapter.capabilities().install != Support::Handoff {
            return;
        }
        let mut batch = Sample::default();
        batch.rows.extend(
            self.active_downloads
                .iter()
                .filter(|r| r.provider == adapter.id() && r.library_id() != game.id)
                .cloned(),
        );
        batch.rows.push(Row {
            game_id: game.id.clone(),
            appid: providers::application(game).product,
            title: game.title.clone(),
            ..Default::default()
        });
        let (rows, _) = adapter.reconcile(
            &mut self.downloads,
            batch,
            &self.active_downloads,
            Instant::now(),
        );
        self.active_downloads = rows;
    }

    pub fn poll_downloads(&mut self) -> Task<Message> {
        if !self.config.steam.enabled
            || self.downloads.scanning
            || self.sleeping
            || crate::net::offline()
        {
            return Task::none();
        }
        self.downloads.scanning = true;
        let cfg = self.config.steam.clone();
        // The same monitor drives the shelf and the Downloads view. Losing
        // focus must not drop active transfers back to stale manifests.
        let query = self.downloads.last_query.is_none_or(|t| {
            t.elapsed()
                >= Duration::from_millis(match self.downloads.misses {
                    6.. => 8000,
                    3.. => 3500,
                    _ => 900,
                })
        });
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || providers::Desktop(&cfg).observe(query))
                    .await
                    .unwrap_or_default()
            },
            |s| Message::DownloadsSample(Box::new(s)),
        )
    }

    pub fn apply_downloads(&mut self, mut sample: Sample) -> Task<Message> {
        self.downloads.scanning = false;
        let sent = sample.queried_at;
        for row in &sample.rows {
            crate::download_trace::observe("receive", row);
        }
        if sent.is_some() {
            self.downloads.last_query = sent;
            if sample.rows.iter().any(|r| r.phase == "Downloading")
                && !sample
                    .rows
                    .iter()
                    .any(|r| r.live_at.is_some() && r.age_secs.is_some_and(|age| age < 2))
            {
                self.downloads.misses = self.downloads.misses.saturating_add(1);
            } else {
                self.downloads.misses = 0;
            }
        }
        if self.sleeping {
            return Task::none();
        }
        let pending = self.config.ui.pending_launcher_installs.len();
        let removed_game = self.completed_downloads.iter().any(|d| {
            d.game_id
                .strip_prefix("steam-")
                .is_some_and(|id| sample.removed.contains(id) && !sample.ready.contains_key(id))
        });
        let focus = self
            .downloads_focus_idx
            .checked_sub(pending)
            .and_then(|i| self.active_downloads.get(i))
            .map(|d| d.job());
        self.completed_downloads.retain(|d| {
            d.source != GameSource::Steam
                || d.game_id
                    .strip_prefix("steam-")
                    .is_some_and(|id| sample.ready.contains_key(id))
        });
        // Rehydrate visible, confirmed recent installs for display only.
        // Never re-run install actions or shortcuts when reopening Gameshelf.
        sample.recent.sort_unstable_by(|a, b| b.cmp(a));
        for (_, id) in &sample.recent {
            let game_id = format!("steam-{id}");
            if self.completed_downloads.len() >= 10 {
                break;
            }
            if self.config.ui.hidden.contains(&game_id)
                || self
                    .completed_downloads
                    .iter()
                    .any(|c| c.game_id == game_id)
            {
                continue;
            }
            if let Some(game) = self.games.iter().find(|g| g.id == game_id && g.installed) {
                self.completed_downloads.push(CompletedDownload {
                    game_id,
                    title: game.title.clone(),
                    source: GameSource::Steam,
                    transferred: sample.transfers.get(id).copied(),
                    peak_bps: None,
                });
            }
        }
        let transfers = std::mem::take(&mut sample.transfers);
        let (rows, done) = providers::Desktop(&self.config.steam).reconcile(
            &mut self.downloads,
            sample,
            &self.active_downloads,
            Instant::now(),
        );
        self.active_downloads = rows;
        let mut tasks = Vec::new();
        if !done.is_empty() || removed_game {
            for row in done {
                let gid = format!("steam-{}", row.appid);
                if let Some(req) = self.downloads.requests.remove(&row.appid) {
                    let uri = format!("steam://rungameid/{}", row.appid);
                    launcher::create_game_shortcuts(
                        &req.title,
                        Some(&uri),
                        None,
                        req.desktop,
                        req.start,
                    );
                }
                self.completed_downloads.retain(|c| c.game_id != gid);
                self.completed_downloads.insert(
                    0,
                    CompletedDownload {
                        transferred: transfers.get(&row.appid).copied().or_else(|| {
                            (row.bytes_to_download > 0).then_some(row.bytes_to_download)
                        }),
                        peak_bps: row.peak_bps,
                        game_id: gid,
                        title: row.title,
                        source: GameSource::Steam,
                    },
                );
            }
            self.completed_downloads.truncate(10);
            tasks.push(self.update(Message::RescanLibrary));
        }
        if let Some(i) =
            focus.and_then(|id| self.active_downloads.iter().position(|d| d.job() == id))
        {
            self.downloads_focus_idx = pending + i;
        }
        let count = pending + self.active_downloads.len() + self.completed_downloads.len();
        self.downloads_focus_idx = self.downloads_focus_idx.min(count.saturating_sub(1));
        if matches!(self.active_modal, ActiveModal::Downloads) {
            for gid in self
                .active_downloads
                .iter()
                .map(|d| d.library_id())
                .chain(self.completed_downloads.iter().map(|d| d.game_id.clone()))
            {
                if let Some(game) = self.games.iter().find(|g| g.id == gid).cloned() {
                    let key = (gid.clone(), false);
                    if !self.cover_handles.contains_key(&key)
                        && !self.failed_covers.contains(&key)
                        && self.loading_covers.insert(key)
                    {
                        let framing = self
                            .config
                            .ui
                            .cover_frames
                            .get(&gid)
                            .copied()
                            .unwrap_or_default();
                        tasks.push(self.spawn_game_cover(game, framing, false, true));
                    }
                }
            }
        }
        if !self
            .active_downloads
            .iter()
            .any(|r| r.provider == ProviderId::Steam)
        {
            self.downloads.misses = 0;
        }
        if self.config.steam.enabled
            && !self.downloads.waiting.is_empty()
            && providers::Desktop(&self.config.steam).connected()
        {
            if let Some((id, req)) = self.downloads.next_desktop(&self.active_downloads) {
                tasks.push(self.dispatch_client(id, req, true));
            }
        }
        // A slow Steam process launch already consumed the interval. Sample
        // again without waiting for another UI timer edge, one scan at a time.
        if sent.is_some_and(|t| t.elapsed() >= Duration::from_millis(900))
            && self.downloads.misses < 3
            && self
                .active_downloads
                .iter()
                .any(|d| d.provider == ProviderId::Steam && d.phase == "Downloading")
        {
            tasks.push(self.poll_downloads());
        }
        Task::batch(tasks)
    }

    pub fn request_client_install(
        &mut self,
        id: String,
        req: Request,
        background: bool,
    ) -> Task<Message> {
        if !valid_id(&id) {
            return Task::none();
        }
        if background && self.downloads.pending(&id, &self.active_downloads) {
            return self.update(Message::OpenDownloads);
        }
        crate::download_trace::event("click", &id);
        self.downloads.misses = 0;
        let launch = if background
            && self
                .active_downloads
                .iter()
                .any(|r| r.provider == ProviderId::Steam)
        {
            self.downloads.waiting.push((id.clone(), false));
            self.downloads.requests.insert(id, req);
            Task::none()
        } else {
            self.dispatch_client(id, req, background)
        };
        Task::batch([launch, self.update(Message::OpenDownloads)])
    }
    fn dispatch_client(&mut self, id: String, mut req: Request, background: bool) -> Task<Message> {
        req.since = Instant::now();
        let cfg = self.config.steam.clone();
        let library = req.root.clone();
        self.active_downloads
            .retain(|r| r.provider != ProviderId::Steam || r.appid != id);
        let generation = self.downloads.reserve_generation(&id);
        self.active_downloads.push(Row {
            generation,
            capabilities: providers::Desktop(&cfg).capabilities(),
            appid: id.clone(),
            title: req.title.clone(),
            phase: "Awaiting".into(),
            ..Default::default()
        });
        self.downloads.requests.insert(id.clone(), req);
        Task::perform(
            async move {
                let client_id = id.clone();
                let sent = tokio::task::spawn_blocking(move || {
                    providers::Desktop(&cfg)
                        .dispatch(Command::Install {
                            id: &client_id,
                            library: &library,
                            background,
                        })
                        .is_ok_and(|v| v.sent())
                })
                .await
                .unwrap_or(false);
                ((id, generation), sent)
            },
            |(key, sent)| Message::SteamDispatchResult(Some(key), sent),
        )
    }
    pub fn steam_dispatch_result(
        &mut self,
        id: Option<(String, u64)>,
        sent: bool,
    ) -> Task<Message> {
        if let Some((id, generation)) = id {
            if self.downloads.generations.get(&id) != Some(&generation) {
                return Task::none();
            }
            if sent {
                self.clear_pending_steam(&id);
            } else if let Some(req) = self.downloads.requests.get_mut(&id) {
                req.since -= Duration::from_secs(31);
            }
        }
        if !sent {
            self.show_toast(i18n::t(
                self.config.language,
                "Steam did not accept the request.",
                "Steam non ha accettato la richiesta.",
            ));
        }
        self.poll_downloads()
    }

    fn clear_pending_steam(&mut self, id: &str) {
        if let Some(p) = self
            .config
            .ui
            .pending_launcher_installs
            .iter()
            .find(|p| p.source == GameSource::Steam && p.appid.as_deref() == Some(id))
        {
            let _ = self.update(Message::RemovePendingLauncher(p.game_id.clone()));
        }
    }
    pub fn begin_steam(&mut self, background: bool) -> Task<Message> {
        let ActiveModal::InstallConfirm(ref gid) = self.active_modal else {
            return Task::none();
        };
        let Some(game) = self
            .games
            .iter()
            .find(|g| &g.id == gid && g.source == GameSource::Steam && !g.installed)
            .cloned()
        else {
            return Task::none();
        };
        let Some(id) = game.appid.filter(|s| valid_id(s)) else {
            self.show_toast(i18n::t(
                self.config.language,
                "A Steam App ID is required.",
                "Manca l'ID del gioco su Steam.",
            ));
            return Task::none();
        };
        if self.downloads.pending(&id, &self.active_downloads) {
            return self.update(Message::OpenDownloads);
        }
        let root = self
            .install_confirm_drives
            .get(self.install_confirm_drive_idx)
            .map(|d| d.root.clone())
            .unwrap_or_default();
        if root.is_empty() && background {
            self.show_toast(i18n::t(
                self.config.language,
                "No Steam library found.",
                "Nessuna libreria Steam trovata.",
            ));
            return Task::none();
        }
        let req = Request {
            title: game.title,
            root,
            desktop: self.install_confirm_desktop_shortcut,
            start: self.install_confirm_start_shortcut,
            since: Instant::now(),
        };
        self.request_client_install(id, req, background)
    }

    pub fn download_action(&mut self, key: JobKey, action: Action) -> Task<Message> {
        if !self
            .active_downloads
            .iter()
            .any(|r| r.job() == key && actions(r).contains(&action))
        {
            return Task::none();
        }
        if key.installation.application.provider != ProviderId::Steam {
            if key.installation.application.provider == ProviderId::Epic {
                if action == Action::Manage && self.config.stores.epic && !crate::net::offline(){
                    let cfg=self.config.steam.clone();
                    return Task::perform(async move {
                        tokio::task::spawn_blocking(move||providers::dispatch(GameSource::Epic,&cfg,Command::Manage).is_ok()).await.unwrap_or(false)
                    },Message::EpicManaged)
                }
                if action == Action::Check {
                    return self.update(Message::RescanLibrary);
                }
                if action == Action::Dismiss {
                    let p = &mut self.config.ui.epic_handoffs;
                    let len = p.len();
                    p.retain(|g| {
                        g.appid.as_ref().unwrap_or(&g.game_id)
                            != &key.installation.application.product
                    });
                    if p.len() != len {
                        let _ = crate::storage::save_config(&self.config);
                    }
                }
            }
            if action == Action::Dismiss {
                self.active_downloads.retain(|r| r.job() != key);
            }
            return Task::none();
        }
        let id = key.installation.application.product;
        match action {
            Action::PauseAll | Action::ResumeAll => {
                if self
                    .downloads
                    .last_control
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
                {
                    return Task::none();
                }
                self.downloads.last_control = Some(Instant::now());
                let cfg = self.config.steam.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            providers::Desktop(&cfg)
                                .dispatch(Command::PauseQueue(action == Action::PauseAll))
                                .is_ok_and(|v| v.sent())
                        })
                        .await
                        .unwrap_or(false)
                    },
                    |sent| Message::SteamDispatchResult(None, sent),
                );
            }
            Action::Manage => return self.update(Message::OpenSteamDownloadsPage),
            Action::Wizard => {
                if let Some(req) = self.downloads.requests.get(&id).cloned() {
                    return self.request_client_install(id, req, false);
                }
            }
            _ => {
                self.downloads.edit_waiting(&id, action);
                if matches!(action, Action::Dismiss | Action::Cancel) {
                    self.downloads.requests.remove(&id);
                    self.active_downloads
                        .retain(|d| d.provider != ProviderId::Steam || d.appid != id);
                }
            }
        }
        self.poll_downloads()
    }

    pub fn download_key(&mut self, key: usize) -> Task<Message> {
        let Some(row) = self
            .downloads_focus_idx
            .checked_sub(self.config.ui.pending_launcher_installs.len())
            .and_then(|i| self.active_downloads.get(i))
        else {
            return Task::none();
        };
        let choices = card_actions(row);
        let choice = match key {
            0 => choices.first().copied(),
            1 => choices
                .iter()
                .copied()
                .find(|a| matches!(a, Action::Cancel | Action::Dismiss)),
            _ => choices
                .get(1)
                .copied()
                .filter(|a| !matches!(a, Action::Cancel | Action::Dismiss)),
        };
        if let Some(act) = choice {
            self.update(Message::DownloadAction(row.job(), act))
        } else if key == 2 {
            if let Some((job, act)) = steam_queue_action(&self.active_downloads) {
                self.update(Message::DownloadAction(job, act))
            } else {
                Task::none()
            }
        } else {
            Task::none()
        }
    }
}

#[cfg(any(test, feature = "developer"))]
pub(crate) mod tests {
    use super::*;
    fn row() -> Row {
        Row {
            capabilities: providers::capabilities(GameSource::Steam, true),
            appid: "1850570".into(),
            phase: "Downloading".into(),
            library: "C".into(),
            bytes_to_download: 80_000_000,
            live_at: Some(100),
            age_secs: Some(0),
            ..Default::default()
        }
    }
    fn request() -> Request {
        Request {
            title: "Sample".into(),
            root: "C".into(),
            desktop: false,
            start: false,
            since: Instant::now(),
        }
    }
    #[test]
    fn only_canonical_numeric_steam_ids() {
        assert!(valid_id("1850570"));
        for id in [
            "",
            "+quit",
            "1 -other",
            "0",
            "0002",
            "4294967296",
            "-18",
            "1/2",
        ] {
            assert!(!valid_id(id));
        }
        assert!(!crate::platform::windows::steam_protocol(
            "steam://install/2 +quit"
        ));
        assert!(!crate::platform::windows::steam_protocol(
            "steam://uninstall/2"
        ));
    }
    #[test]
    fn suspension_is_preserved_through_stopping_and_clears_on_resume() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 18, 19, 15, 12)
            .unwrap()
            .timestamp();
        let data="[2026-12-18 19:15:11] Current download rate: 640.0 Mbps\n\
        [2026-12-18 19:15:12] AppID 12 update canceled : Disabled (Suspended)\n\
        [2026-12-18 19:15:12] AppID 12 App update changed : Running Update,Downloading,Staging,Stopping,\n\
        [2026-12-18 19:15:12] AppID 12 App update changed : None";
        let log = parse_log(data, now);
        assert_eq!(log.phases["12"].0, "Paused");
        assert_eq!(log.rate, Some((80_000_000, 1)));
        let more=format!("{data}\n[2026-12-18 19:15:21] AppID 12 App update changed : Running Update,Downloading,Staging,");
        let later = parse_log(&more, now + 71);
        assert_eq!(later.phases["12"].0, "Downloading");
        assert_eq!(later.rate, None);
    }
    #[test]
    fn only_matching_complete_live_reports_are_used() {
        let stamp = "[2026-12-18 19:24:23] ";
        let text = [
            "App Update Info 19 : No Error",
            " - State flags : Running Update, Downloading, Staging",
            " - Downloading : 54069430528/80428038896 bytes (67%)",
            " - Staging : 53478489102/79794891886 bytes (67%)",
            " - Committing : 0/79794891886 bytes",
            "App Update Info 19 : No Error",
            " - Downloading : 1/5",
            "App Update Info 199 : No Error",
            " - State flags : Downloading",
            " - Downloading : 2/5",
        ]
        .map(|s| format!("{stamp}{s}"))
        .join("\n");
        let b = status_block(&text, "19").unwrap();
        assert_eq!(b.phase, "Downloading");
        assert_eq!(b.transfer, Some((54069430528, 80428038896)));
        assert_eq!(b.stage, Some((53478489102, 79794891886)));
        assert!(status_block(&text, "199").is_none());
        assert_eq!(counter("101/100 bytes"), None);
        assert_eq!(counter("0/0 bytes"), None);
    }

    #[test]
    fn revised_depot_total_and_one_second_samples_replace_the_manifest() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 19, 0, 36, 1)
            .unwrap()
            .timestamp();
        let reply = [
            "App Update Info 2624870 : No Error",
            " - State flags : Running Update, Downloading, Staging",
            " - Downloading : 292110736/23644349376 bytes (1%)",
            " - Staging : 127000000/28373913990 bytes",
            " - Committing : 0/28373913990 bytes",
        ]
        .map(|s| format!("[2026-12-19 00:36:01] {s}"))
        .join("\n");
        let mut rows = [Row {
            appid: "2624870".into(),
            bytes_to_download: 23634699360,
            live_at: None,
            age_secs: Some(5),
            ..row()
        }];
        apply_status(&reply, &mut rows, now);
        let r = &mut rows[0];
        assert_eq!(
            (r.bytes_downloaded, r.bytes_to_download),
            (292110736, 23644349376)
        );
        let mut meter = Meter::default();
        let at = Instant::now();
        meter.observe(r, at);
        for tick in 1..=5 {
            r.bytes_downloaded += 80_000_000;
            r.live_at = Some(now + tick);
            meter.observe(r, at + Duration::from_secs(tick as u64));
            assert_eq!(r.speed_bps, Some(80_000_000));
        }
        let current = rows[0].bytes_downloaded;
        rows[0].age_secs = Some(2);
        apply_status(&reply, &mut rows, now + 5);
        assert_eq!(rows[0].bytes_downloaded, current);
    }

    #[test]
    fn fractional_percent_never_rounds_up_to_complete() {
        assert_eq!(percent(0, 0), "0.0");
        assert_eq!(percent(292110736, 23644349376), "1.2");
        assert_eq!(percent(u64::MAX - 1, u64::MAX), "99.9");
        assert_eq!(percent(100, 100), "100");
    }

    #[test]
    fn duplicated_console_second_still_updates_live_speed() {
        let mut r = row();
        let mut meter = Meter::default();
        let now = Instant::now();
        meter.observe(&mut r, now);
        r.bytes_downloaded = 9_000_000;
        meter.observe(&mut r, now + Duration::from_millis(900));
        assert_eq!(r.speed_bps, Some(10_000_000));
        r.age_secs = Some(5);
        meter.observe(&mut r, now + Duration::from_secs(6));
        assert_eq!((r.speed_bps, r.eta_secs), (None, None));
    }

    #[test]
    fn rates_use_sample_time_and_expire_on_pause_or_stall() {
        let mut meter = Meter::default();
        let now = Instant::now();
        let mut r = row();
        r.staged = Some((50_000_000, 90_000_000));
        meter.observe(&mut r, now);
        assert!(r.speed_bps.is_none());
        r.bytes_downloaded = 40_000_000;
        r.live_at = Some(104);
        // Use the worker's observation instant even if UI delivery is late.
        meter.observe(&mut r, now + Duration::from_secs(4));
        assert_eq!(
            (r.speed_bps, r.peak_bps, r.eta_secs),
            (Some(10_000_000), Some(10_000_000), Some(4))
        );
        r.age_secs = Some(18);
        meter.observe(&mut r, now + Duration::from_secs(23));
        assert_eq!((r.speed_bps, r.eta_secs), (None, None));
        assert_eq!(r.bytes_downloaded, 40_000_000);
        r.paused = true;
        meter.observe(&mut r, now + Duration::from_secs(24));
        assert!(meter.last.is_none());
        r.paused = false;
        r.bytes_downloaded = 3;
        meter.observe(&mut r, now + Duration::from_secs(25));
        assert!(r.peak_bps.is_none());
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d01_pending_and_discovered_transfers_suppress_duplicate_dispatch() {
        let mut manager = Manager::default();
        let id = "1850570";
        assert!(!manager.pending(id, &[]));
        manager.requests.insert(id.into(), request());
        assert!(manager.pending(id, &[]));
        let (rows, _) = manager.reconcile(Sample::default(), &[], Instant::now());
        assert_eq!(rows.len(), 1);
        assert!(manager.pending(id, &rows));
        let fresh = Manager::default();
        assert!(fresh.pending(id, &[row()]));
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d02_duplicates_and_out_of_order_never_create_a_peak() {
        let start = Instant::now();
        let mut m = Manager::default();
        let mut rows = Vec::new();
        let mib = 1024 * 1024;
        for (ms, ts, n, expected) in [
            (0, 100, 0, 0),
            (1000, 101, 4, 4),
            (1500, 101, 4, 4),
            (1700, 100, 0, 4),
            (1800, 100, 28, 4),
            (2000, 102, 8, 8),
        ] {
            let frame = Row {
                bytes_downloaded: n * mib,
                live_at: Some(ts),
                ..row()
            };
            let (new, ready) = m.reconcile(
                Sample {
                    rows: vec![frame],
                    ..Default::default()
                },
                &rows,
                start + Duration::from_millis(ms),
            );
            assert!(ready.is_empty());
            assert_eq!(new[0].bytes_downloaded, expected * mib);
            if n == 8 {
                assert_eq!(new[0].speed_bps, Some(4 * mib));
                assert_eq!(new[0].peak_bps, Some(4 * mib));
            }
            rows = new;
        }
    }

    #[cfg_attr(test, test)]
    pub(crate) fn reunion_release_trace_replays_at_monotonic_intervals() {
        let start = Instant::now();
        let mut meter = Meter::default();
        let mut first = None;
        let mut previous = 0;
        for line in include_str!("../tests/fixtures/reunion-steam.tsv")
            .lines()
            .skip(1)
        {
            let v: Vec<u64> = line.split('\t').map(|s| s.parse().unwrap()).collect();
            let [ms, bytes, total, delay, old_rate, stamp] = v[..] else {
                panic!("invalid timing record")
            };
            first.get_or_insert(ms);
            assert!(delay <= 250);
            if previous > 0 {
                assert!((1..=1500).contains(&(ms - previous)));
            }
            let mut r = Row {
                bytes_downloaded: bytes,
                bytes_to_download: total,
                live_at: Some(stamp as i64),
                ..row()
            };
            meter.observe(&mut r, start + Duration::from_millis(ms));
            // The old release divided a 1.083 s interval by two whole
            // console seconds. Catch the three resulting false troughs.
            match ms {
                267592 | 291565 | 327594 => {
                    assert!(r.speed_bps.unwrap() > old_rate + 10_000_000);
                }
                249571 | 382199 => assert!(r.speed_bps.unwrap().abs_diff(old_rate) < 300_000),
                _ => {}
            }
            assert!(r.peak_bps.unwrap_or_default() < 100_000_000);
            previous = ms;
        }
        assert!(previous - first.unwrap() >= 120_000);
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d03_outage_does_not_invent_progress_and_recovers_after_two_samples() {
        let mut meter = Meter::default();
        let mut r = row();
        let start = Instant::now();
        meter.observe(&mut r, start);
        r.bytes_downloaded = 4_000_000;
        r.live_at = Some(101);
        meter.observe(&mut r, start + Duration::from_secs(1));
        assert_eq!(r.speed_bps, Some(4_000_000));
        for age in 1..=79 {
            meter.observe(&mut r, start + Duration::from_secs(age + 1));
            assert_eq!(r.bytes_downloaded, 4_000_000);
            assert_eq!(r.stale_secs, age);
            if age >= 3 {
                assert_eq!((r.speed_bps, r.eta_secs), (None, None));
            }
        }
        r.live_at = Some(181);
        r.bytes_downloaded = 40_000_000;
        meter.observe(&mut r, start + Duration::from_secs(81));
        assert_eq!((r.speed_bps, r.eta_secs), (None, None));
        r.live_at = Some(182);
        r.bytes_downloaded += 3_000_000;
        meter.observe(&mut r, start + Duration::from_secs(82));
        assert_eq!(r.speed_bps, Some(3_000_000));
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d04_previous_scan_cannot_finish_a_new_request() {
        let mut m = Manager::default();
        let request = request();
        let start = request.since;
        m.requests.insert("31".into(), request);
        let mut sample = Sample {
            started_at: Some(start - Duration::from_millis(1)),
            ..Default::default()
        };
        sample.ready.insert("31".into(), "C".into());
        let (rows, done) = m.reconcile(sample, &[], start);
        assert!(done.is_empty());
        assert_eq!(rows[0].phase, "Awaiting");
    }

    #[test]
    fn papers_please_final_reply_after_a_partial_transfer_waits_for_install() {
        let stamp = Local
            .with_ymd_and_hms(2026, 12, 19, 21, 20, 3)
            .unwrap()
            .timestamp();
        let reply = [
            "App Update Info 239030 : No Error",
            " - State flags : None",
            " - Downloading : 35743872/35743872 bytes (100%)",
            " - Committing : 90722693/90722693 bytes (100%)",
        ]
        .map(|s| format!("[2026-12-19 21:20:03] {s}"))
        .join("\n");
        let mut rows = [Row {
            appid: "239030".into(),
            live_at: None,
            age_secs: Some(1),
            bytes_to_download: 35_743_872,
            ..row()
        }];
        apply_status(&reply.replace("35743872/", "30804336/"), &mut rows, stamp);
        assert!(rows[0].live_at.is_none());
        apply_status(&reply, &mut rows, stamp);
        assert_eq!(rows[0].phase, "Finishing");
        assert_eq!(rows[0].bytes_downloaded, 35_743_872);
        let mut m = Manager::default();
        let (new, done) = m.reconcile(
            Sample {
                rows: rows.to_vec(),
                ..Default::default()
            },
            &[],
            Instant::now(),
        );
        assert_eq!(new.len(), 1);
        assert!(done.is_empty());
    }
    #[test]
    fn papers_please_staging_cannot_rewind_to_zero_on_a_late_manifest() {
        let now = Local::now().timestamp();
        let staged = Row {
            appid: "239030".into(),
            phase: "Staging".into(),
            bytes_downloaded: 35_743_872,
            bytes_to_download: 35_743_872,
            live_at: Some(now - 2),
            ..row()
        };
        let late = Row {
            phase: "Downloading".into(),
            bytes_downloaded: 0,
            age_secs: Some(1),
            live_at: None,
            ..staged.clone()
        };
        let mut m = Manager::default();
        let (rows, done) = m.reconcile(
            Sample {
                rows: vec![late],
                ..Default::default()
            },
            &[staged],
            Instant::now(),
        );
        assert_eq!(rows[0].bytes_downloaded, 35_743_872);
        assert_eq!(rows[0].phase, "Finishing");
        assert!(done.is_empty());
    }
    #[cfg_attr(test, test)]
    pub(crate) fn d05_transfer_and_verification_never_unlock_play_early() {
        let start = Instant::now();
        let mut m = Manager::default();
        let mut rows = vec![];
        for phase in [
            "Finishing",
            "Verifying",
            "Failed",
            "Downloading",
            "Committing",
        ] {
            let frame = Row {
                phase: phase.into(),
                bytes_downloaded: 80_000_000,
                ..row()
            };
            let (new, done) = m.reconcile(
                Sample {
                    rows: vec![frame],
                    ..Default::default()
                },
                &rows,
                start,
            );
            assert!(done.is_empty());
            assert_eq!(new.len(), 1);
            assert_eq!(new[0].phase, phase);
            rows = new;
        }
        let mut ready = Sample::default();
        ready.ready.insert("1850570".into(), "C".into());
        let (empty, done) = m.reconcile(ready.clone(), &rows, start);
        assert!(empty.is_empty());
        assert_eq!(done.len(), 1);
        assert!(m.reconcile(ready, &empty, start).1.is_empty());
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d07_corrupt_steam_reply_preserves_the_manifest() {
        let mut rows = [Row {
            live_at: None,
            bytes_downloaded: 8192,
            ..row()
        }];
        let stamp = Local
            .with_ymd_and_hms(2026, 12, 19, 0, 36, 1)
            .unwrap()
            .timestamp();
        let raw = [
            "App Update Info 1850570 : No Error",
            " - State flags : Downloading",
            " - Downloading : invalid/64",
            " - Committing : 0/0",
        ]
        .map(|s| format!("[2026-12-19 00:36:01] {s}"))
        .join(
            "
",
        );
        apply_status(&raw, &mut rows, stamp);
        assert_eq!((rows[0].live_at, rows[0].bytes_downloaded), (None, 8192));
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d08_restart_and_reconnect_never_resubmit_an_external_job() {
        let external = Sample {
            rows: vec![row()],
            ..Default::default()
        };
        let mut manager = Manager::default();
        let mut rows = vec![];
        for sample in [
            external.clone(),
            Sample::default(),
            external.clone(),
            external,
        ] {
            let (new, done) = manager.reconcile(sample, &rows, Instant::now());
            assert!(done.is_empty());
            assert_eq!(new.len(), 1);
            assert!(manager.next_desktop(&new).is_none());
            assert!(manager.requests.is_empty());
            rows = new;
        }
        assert_eq!(rows[0].phase, "Downloading");
    }

    #[cfg_attr(test, test)]
    pub(crate) fn d06_pause_is_explicitly_global_for_desktop_jobs() {
        let mut d = row();
        assert_eq!(actions(&d), vec![Action::PauseAll, Action::Manage]);
        d.paused = true;
        d.phase = "Paused".into();
        assert_eq!(actions(&d), vec![Action::ResumeAll, Action::Manage]);
        assert_eq!(card_actions(&d), vec![Action::Manage]);
        assert_eq!(
            steam_queue_action(&[d.clone()]),
            Some((d.job(), Action::ResumeAll))
        );
        d.phase = "Held".into();
        assert!(!actions(&d).contains(&Action::ResumeAll));
        assert!(steam_queue_action(&[d]).is_none());
    }
    #[test]
    fn missing_manifests_are_not_completions() {
        let mut manager = Manager::default();
        let now = Instant::now();
        let (old, done) = manager.reconcile(Sample::default(), &[row()], now);
        assert!(done.is_empty());
        assert_eq!(old[0].phase, "Missing");
        let mut sample = Sample::default();
        sample.ready.insert("1850570".into(), "D".into());
        assert!(manager.reconcile(sample, &old, now).1.is_empty());
        let mut sample = Sample::default();
        sample.removed.insert("1850570".into());
        let (rows, done) = manager.reconcile(sample, &old, now);
        assert!(done.is_empty() && rows.is_empty());
        let mut sample = Sample::default();
        sample.ready.insert("1850570".into(), "C".into());
        let (rows, done) = manager.reconcile(sample, &old, now);
        assert!(rows.is_empty());
        assert_eq!(done.len(), 1);
    }

    #[cfg_attr(test, test)]
    pub(crate) fn timeout_offers_the_explicit_wizard_without_retrying() {
        let mut manager = Manager::default();
        let req = request();
        let now = req.since;
        manager.requests.insert("31".into(), req);
        let (rows, _) = manager.reconcile(Sample::default(), &[], now);
        assert_eq!(rows[0].phase, "Awaiting");
        let (rows, done) =
            manager.reconcile(Sample::default(), &rows, now + Duration::from_secs(30));
        assert!(done.is_empty());
        assert_eq!(actions(&rows[0]), vec![Action::Wizard, Action::Dismiss]);
    }

    #[cfg_attr(test, test)]
    pub(crate) fn session_queue_never_takes_over_an_external_download() {
        let mut manager = Manager::default();
        for id in ["1", "2", "3", "4"] {
            manager.requests.insert(id.into(), request());
            manager.waiting.push((id.into(), false));
        }
        manager.edit_waiting("1", Action::Pause);
        manager.edit_waiting("4", Action::First);
        manager.edit_waiting("3", Action::Cancel);
        assert!(!manager.requests.contains_key("3"));
        let mut external = row();
        external.appid = "4".into();
        let (rows, _) = manager.reconcile(
            Sample {
                rows: vec![external],
                ..Default::default()
            },
            &[],
            Instant::now(),
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(actions(&rows[0]), vec![Action::PauseAll, Action::Manage]);
        assert_eq!(actions(&rows[1]), vec![Action::Resume, Action::Cancel]);
        assert!(manager.next_desktop(&rows).is_none());
        assert_eq!(manager.next_desktop(&rows[1..]).unwrap().0, "2");
        assert!(manager.next_desktop(&rows[1..]).is_none());
        manager.edit_waiting("1", Action::Resume);
        assert_eq!(manager.next_desktop(&rows[1..]).unwrap().0, "1");
    }

    #[test]
    fn files_and_completed_manifest_must_agree() {
        let root = std::env::temp_dir().join(format!(
            "gameshelf-fixture-{}-{}",
            std::process::id(),
            Local::now().timestamp_nanos_opt().unwrap()
        ));
        let apps = root.join("steamapps");
        let dir = apps.join("common").join("Example");
        fs::create_dir_all(&dir).unwrap();
        let cfg = SteamConfig {
            path: root.to_string_lossy().to_string(),
            ..Default::default()
        };
        let acf = apps.join("appmanifest_19.acf");
        let body = |flags| {
            format!(
                r#""AppState" {{ "appid" "19" "name" "Example" "StateFlags" "{flags}" "installdir" "Example" "BytesDownloaded" "20" "BytesToDownload" "20" }}"#
            )
        };
        fs::write(&acf, body(1028)).unwrap();
        let sample = scan(&cfg, false);
        assert_eq!(sample.rows[0].phase, "Finishing");
        assert!(sample.ready.is_empty());
        fs::write(&acf, body(4)).unwrap();
        assert!(scan(&cfg, false).ready.is_empty());
        let file = dir.join("example.dat");
        fs::write(&file, b"fixture").unwrap();
        let logs = root.join("logs");
        fs::create_dir(&logs).unwrap();
        let log = logs.join("content_log.txt");
        fs::write(
            &log,
            format!(
                "[{}] AppID 19 finished update, 1 mounted depots",
                Local::now().format("%Y-%m-%d %H:%M:%S")
            ),
        )
        .unwrap();
        let sample = scan(&cfg, false);
        assert!(sample.ready.contains_key("19"));
        assert_eq!(sample.transfers["19"], 20);
        assert_eq!(sample.recent[0].1, "19");
        fs::remove_file(log).unwrap();
        fs::remove_dir(logs).unwrap();
        fs::write(&acf, body(4).trim_end_matches('}')).unwrap();
        assert!(scan(&cfg, false).ready.is_empty());
        fs::remove_file(file).unwrap();
        fs::remove_file(acf).unwrap();
        for folder in [&dir, dir.parent().unwrap(), &apps, &root] {
            fs::remove_dir(folder).unwrap();
        }
    }
}
