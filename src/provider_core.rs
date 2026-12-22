//! Platform-independent library and transfer values. No Windows, UI or I/O dependencies.
//! Check independently with rustc --edition 2021 --test src/provider_core.rs.
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProviderId {
    #[default]
    Steam,
    Epic,
    Gog,
    Ubisoft,
    Ea,
    Xbox,
    Minecraft,
    Rockstar,
    BattleNet,
    Riot,
    HoyoPlay,
    Itch,
    Local,
    Emulator,
}
impl ProviderId {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Gog => "GOG",
            Self::Ubisoft => "Ubisoft",
            Self::Ea => "EA",
            Self::Xbox => "Xbox",
            Self::Minecraft => "Minecraft",
            Self::Rockstar => "Rockstar",
            Self::BattleNet => "Battle.net",
            Self::Riot => "Riot",
            Self::HoyoPlay => "HoYoPlay",
            Self::Itch => "itch.io",
            Self::Local => "PC",
            Self::Emulator => "Emulator",
        }
    }
}

/// Product IDs are opaque. An empty edition means the provider has not distinguished one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ApplicationId {
    pub provider: ProviderId,
    pub product: String,
    pub edition: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Installation {
    pub application: ApplicationId,
    pub profile: String,
    pub destination: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JobKey {
    pub installation: Installation,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Support {
    #[default]
    Unavailable,
    Direct,
    Handoff,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    None,
    Job,
    Provider,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub discover: bool,
    pub launch: Support,
    pub observe_process: bool,
    pub install: Support,
    pub remove: Support,
    pub update: Support,
    pub progress: bool,
    pub pause_resume: Scope,
    pub cancel: Scope,
    pub manage: Support,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted,
    HandedOff,
    Unavailable,
    Failed,
}
impl Outcome {
    pub fn sent(self) -> bool {
        matches!(self, Self::Accepted | Self::HandedOff)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Installed,
    MissingPath,
    Known,
    FileDetected,
    Unknown,
}

#[derive(Debug, Clone, Default)]
pub struct DownloadSnapshot {
    pub provider: ProviderId,
    pub appid: String,
    pub game_id: String,
    pub edition: String,
    pub profile: String,
    pub generation: u64,
    pub capabilities: Capabilities,
    pub title: String,
    pub bytes_downloaded: u64,
    pub bytes_to_download: u64,
    pub state_flags: u32,
    pub paused: bool,
    pub staged: Option<(u64, u64)>,
    pub speed_bps: Option<u64>,
    pub peak_bps: Option<u64>,
    pub eta_secs: Option<u64>,
    pub age_secs: Option<u64>,
    pub live_at: Option<i64>,
    pub sample_seq: u64,
    pub stale_secs: u64,
    pub target_build: String,
    pub library: String,
    pub phase: String,
    pub install_dir: Option<String>,
    pub cover_path: Option<String>,
}

impl DownloadSnapshot {
    pub fn job(&self) -> JobKey {
        JobKey {
            installation: Installation {
                application: ApplicationId {
                    provider: self.provider,
                    product: self.appid.clone(),
                    edition: self.edition.clone(),
                },
                profile: self.profile.clone(),
                destination: self.library.clone(),
            },
            generation: self.generation,
        }
    }
    pub fn library_id(&self) -> String {
        if self.game_id.is_empty() {
            format!(
                "{}-{}",
                self.provider.label().to_ascii_lowercase(),
                self.appid
            )
        } else {
            self.game_id.clone()
        }
    }
}
#[derive(Default)]
pub struct Meter {
    pub(crate) last: Option<(u64, Instant, Option<i64>)>,
    previous_bytes: u64,
    identity: (String, String, u64),
    average: Option<f64>,
    peak: Option<u64>,
    fresh_at: Option<Instant>,
    last_observation: Option<(Option<i64>, u64)>,
}
impl Meter {
    pub fn observe(&mut self, row: &mut DownloadSnapshot, now: Instant) {
        let key = (
            row.library.clone(),
            row.target_build.clone(),
            row.bytes_to_download,
        );
        if key != self.identity || self.previous_bytes > row.bytes_downloaded {
            *self = Self {
                identity: key,
                ..Default::default()
            };
        }
        let observation = (row.live_at, row.bytes_downloaded);
        if self.last_observation != Some(observation) {
            self.last_observation = Some(observation);
            self.fresh_at = Some(now);
        }
        self.previous_bytes = row.bytes_downloaded;
        row.speed_bps = None;
        row.eta_secs = None;
        row.peak_bps = self.peak;
        if row.paused
            || !matches!(row.phase.as_str(), "Downloading" | "Started" | "Preparing")
            || row.bytes_to_download == 0
            || row.bytes_downloaded >= row.bytes_to_download
        {
            self.last = None;
            self.average = None;
            return;
        }
        row.stale_secs = self
            .fresh_at
            .map_or(0, |t| now.saturating_duration_since(t).as_secs())
            .max(row.age_secs.unwrap_or_default());
        if row.stale_secs >= 3 {
            self.last = None;
            self.average = None;
            return;
        }
        let current = row.bytes_downloaded;
        let point = (current, now, row.live_at);
        let (last, at, stamp) = *self.last.get_or_insert(point);
        if row.live_at.is_some() != stamp.is_some() {
            self.last = Some(point);
            self.average = None;
            return;
        }
        let elapsed = now.saturating_duration_since(at).as_secs_f64();
        // Console timestamps are whole seconds. A pair of successive
        // replies can have the same timestamp, or straddle two boundaries.
        let dt = match (row.live_at, stamp) {
            (Some(cur), Some(prev)) if cur < prev => -1.0,
            (Some(cur), Some(prev)) if cur == prev && current == last => 0.0,
            (Some(cur), Some(prev)) if cur - prev > 5 => -1.0,
            _ => elapsed,
        };
        if dt < 0.0 || dt > 5.0 || elapsed > 5.0 {
            self.average = None;
            self.last = Some(point);
            return;
        }
        if current == last
            && (dt > 0.0 && row.live_at.is_some()
                || now.saturating_duration_since(at).as_secs() > 15)
        {
            self.average = None;
            self.last = Some(point);
            return;
        }
        if current > last && dt > 0.0 {
            let rate = (current - last) as f64 / dt;
            let smooth = self
                .average
                .map_or(rate, |prev| prev + (rate - prev) * (1. - (-dt / 3.5).exp()));
            self.average = Some(smooth);
            self.last = Some(point);
            self.peak = Some(self.peak.unwrap_or_default().max(rate.round() as u64));
            row.peak_bps = self.peak;
        }
        if let Some(speed) = self.average.filter(|v| *v >= 1.) {
            row.speed_bps = Some(speed.round() as u64);
            row.eta_secs = Some(((row.bytes_to_download - current) as f64 / speed).ceil() as u64);
            if row.phase == "Started" || row.phase == "Preparing" {
                row.phase = "Downloading".into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_keeps_provider_edition_profile_destination_and_generation() {
        let a = DownloadSnapshot {
            appid: "one".into(),
            library: "A".into(),
            target_build: "100".into(),
            ..Default::default()
        };
        let mut b = a.clone();
        b.provider = ProviderId::Epic;
        assert_ne!(a.job(), b.job());
        b = a.clone();
        b.edition = "deluxe".into();
        assert_ne!(a.job(), b.job());
        b = a.clone();
        b.profile = "second".into();
        assert_ne!(a.job(), b.job());
        b = a.clone();
        b.library = "B".into();
        assert_ne!(a.job(), b.job());
        b = a.clone();
        b.generation = 1;
        assert_ne!(a.job(), b.job());
        b = a.clone();
        b.title = "a new title".into();
        assert_eq!(a.job(), b.job());
    }

    #[test]
    fn meter_resets_on_build_and_total_even_when_the_job_is_unchanged() {
        let mut meter = Meter::default();
        let now = Instant::now();
        let mut row = DownloadSnapshot {
            phase: "Downloading".into(),
            bytes_to_download: 1000,
            ..Default::default()
        };
        for (t, n, total, build, rate) in [
            (0, 1, 1000, "a", None),
            (1, 5, 1000, "a", Some(4)),
            (2, 7, 500, "a", None),
            (3, 12, 500, "a", Some(5)),
            (4, 40, 500, "b", None),
        ] {
            row.bytes_downloaded = n;
            row.bytes_to_download = total;
            row.target_build = build.to_string();
            meter.observe(&mut row, now + std::time::Duration::from_secs(t));
            assert_eq!(row.speed_bps, rate);
            assert_eq!(row.peak_bps, rate);
        }
    }
}
