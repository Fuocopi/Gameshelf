//! Compiled offline checks. The dispatcher has a fixed list and accepts no commands,
// URLs, paths or account data. Each run owns its transient in-memory library and queue.
use super::events;
use crate::{
    downloads::{self, Manager, Sample},
    model::{AppConfig, Game, GameSource},
    provider_core::{DownloadSnapshot as Row, Meter, ProviderId},
    providers, scanners, support,
};
use std::time::{Duration, Instant};

pub const OFFLINE: usize = 12;
pub const LIVE: usize = 16;
pub const CASES: [(&str, &str, &str, &str); 16] = [
    (
        "D01",
        "Steam",
        "Dispatch",
        "One request after duplicate clicks and timeout",
    ),
    (
        "D02",
        "Steam",
        "Sample order",
        "4 MiB/s without an inflated peak",
    ),
    (
        "D03",
        "Steam",
        "Freshness",
        "Clear speed at 3 s and recover after two samples",
    ),
    (
        "D04",
        "Steam",
        "Generation",
        "Ignore an old attempt's completion",
    ),
    (
        "D05",
        "Steam",
        "Verification",
        "One completion after installation is confirmed",
    ),
    (
        "D06",
        "Steam",
        "Pause scope",
        "Only explicit global control on Steam",
    ),
    (
        "D07",
        "Steam + Epic",
        "Malformed status",
        "Preserve Steam counters while the second job advances",
    ),
    (
        "D08",
        "Steam",
        "Restart",
        "Recover exactly one job without a new request",
    ),
    (
        "L01",
        "Epic",
        "Launcher",
        "Reject invalid handlers and stop after canceled setup",
    ),
    (
        "L02",
        "Library",
        "Offline cache",
        "Build shelves with no online capabilities",
    ),
    (
        "S01",
        "Security",
        "Privacy",
        "Suppress secrets and credential URLs",
    ),
    (
        "S02",
        "Security",
        "Installer",
        "Reject untrusted release metadata before execution",
    ),
    (
        "W01",
        "Windows",
        "First click",
        "Five tray trials and two cold starts without focus theft",
    ),
    (
        "W02",
        "Windows",
        "Freshness",
        "120 seconds on a 20-40 GB title with p95 gap <= 1.5 s",
    ),
    (
        "W03",
        "Windows",
        "Install and remove",
        "Verify the destination, Play and confirmed removal",
    ),
    (
        "W04",
        "Windows",
        "Resource use",
        "Ten matched library, launch and minimize cycles",
    ),
];

#[derive(Debug, Clone)]
pub struct Run {
    pub case: &'static str,
    pub passed: bool,
    pub actual: String,
    pub ms: u64,
    pub at: String,
    pub op: u64,
    pub build: String,
    pub client: String,
}
pub fn build() -> String {
    format!(
        "{} / {} / dev{}{}",
        support::REVISION,
        support::PROFILE,
        if cfg!(feature = "simulation") {
            "+sim"
        } else {
            ""
        },
        if cfg!(feature = "profiling") {
            "+perf"
        } else {
            ""
        }
    )
}
fn fixture_library(n: usize) -> Vec<Game> {
    let mut games = (0..n)
        .map(|id| Game {
            id: format!("custom-{id}"),
            appid: None,
            title: format!("Fixture {id}"),
            source: GameSource::Custom,
            shelf_id: "pc".into(),
            installed: true,
            exe_path: None,
            launch_args: None,
            install_dir: None,
            size_bytes: 0,
            steam_minutes: 0,
            last_played: 0,
            cover_path: None,
            cover_url: None,
            hero_path: None,
            hero_url: None,
            info: Default::default(),
        })
        .collect();
    let mut cfg = AppConfig::default();
    cfg.steam.enabled = false;
    scanners::normalize_library(&mut games, &cfg);
    assert_eq!(games.len(), n);
    assert!(!scanners::build_shelves(&games, &cfg, &Default::default()).is_empty());
    games
}

fn check(id: usize) -> String {
    use downloads::tests::*;
    match id {
        0 => {
            d01_pending_and_discovered_transfers_suppress_duplicate_dispatch();
            timeout_offers_the_explicit_wizard_without_retrying();
            "1 reservation / 0 automatic retries"
        }
        1 => {
            d02_duplicates_and_out_of_order_never_create_a_peak();
            "4 MiB/s / duplicate and older samples ignored"
        }
        2 => {
            d03_outage_does_not_invent_progress_and_recovers_after_two_samples();
            "79 s stall / speed cleared / recovered on sample 2"
        }
        3 => {
            d04_previous_scan_cannot_finish_a_new_request();
            "0 stale completions"
        }
        4 => {
            d05_transfer_and_verification_never_unlock_play_early();
            "0 early / 1 verified completion"
        }
        5 => {
            d06_pause_is_explicitly_global_for_desktop_jobs();
            session_queue_never_takes_over_an_external_download();
            "Provider scope / external queue preserved"
        }
        6 => {
            d07_corrupt_steam_reply_preserves_the_manifest();
            providers::tests::d07_bad_steam_observation_does_not_stall_a_second_source();
            "Manifest fallback / independent Epic fixture advanced"
        }
        7 => {
            d08_restart_and_reconnect_never_resubmit_an_external_job();
            "1 restored / 0 submitted"
        }
        8 => {
            crate::launcher::epic_protocol_requires_the_launcher_executable();
            crate::providers::epic::canceled_setup_stays_pending();
            "Invalid handlers rejected / 1 canceled setup / 0 retries"
        }
        9 => {
            let games = fixture_library(2);
            assert!(!providers::capabilities(GameSource::Steam, false).progress);
            assert_eq!(games.len(), 2);
            "2 local entries / Steam progress unavailable"
        }
        10 => {
            assert_eq!(
                crate::privacy::diagnostic("password=fake token=fixture Guard=12345"),
                "[redacted event]"
            );
            assert!(!crate::net::web_link(
                "https://user:fake@example.org/?token=fixture"
            ));
            assert_eq!(crate::net::known_host("not-allowlisted.invalid"), "-");
            "0 secrets retained / unsafe URL blocked"
        }
        11 => {
            assert!(crate::updater::trusted_release(
                "v1",
                "https://untrusted.invalid/package",
                999999,
                None
            )
            .is_none());
            assert!(
                crate::launcher::store_install_uri(GameSource::Steam, Some("1 +quit"), None)
                    .is_none()
            );
            "Bad release and injected store target rejected"
        }
        _ => unreachable!(),
    }
    .into()
}

pub const REUNION: &str = "M1";
pub(super) fn reunion_samples() -> impl Iterator<Item = [u64; 6]> {
    include_str!("../../tests/fixtures/reunion-steam.tsv")
        .lines()
        .skip(1)
        .map(|line| {
            let mut fields = line.split('\t');
            let row = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
            assert!(fields.next().is_none());
            row
        })
}

fn replay(legacy: bool) -> (bool, String) {
    let mut meter = Meter::default();
    let clock = Instant::now();
    let mut matches = 0;
    let mut count = 0;
    let mut first = String::new();
    for [ms, n, total, _, recorded, stamp] in reunion_samples() {
        let mut row = Row {
            bytes_downloaded: n,
            bytes_to_download: total,
            live_at: Some(stamp as i64),
            phase: "Downloading".into(),
            ..Default::default()
        };
        meter.observe(&mut row, clock + Duration::from_millis(ms));
        if matches!(ms, 267592 | 291565 | 327594) {
            count += 1;
            let current = meter_value(&row);
            let actual = if legacy { recorded } else { current };
            if actual > recorded + 10_000_000 {
                matches += 1
            }
            if first.is_empty() {
                first = format!("{ms} ms / captured {recorded} B/s / monotonic {current} B/s")
            }
        }
    }
    (matches==3&&count==3,format!("{matches}/3 corrected. {first}. Whole-second timestamps distort the sampling interval."))
}
fn meter_value(row: &Row) -> u64 {
    row.speed_bps.unwrap_or_default()
}

#[cfg(feature = "simulation")]
pub const SIM: [(&str, &str); 7] = [
    ("SIM1", "10,000 games"),
    ("SIM2", "150 GB transfer"),
    ("SIM3", "79 s stall"),
    ("SIM4", "Format change"),
    ("SIM5", "No free space"),
    ("SIM6", "Offline mode"),
    ("SIM7", "Launcher restart"),
];

#[cfg(feature = "simulation")]
fn simulate(i: usize) -> String {
    use crate::providers::Provider;
    struct MemoryProvider {
        now: usize,
        free: u64,
    }
    impl Provider for MemoryProvider {
        fn id(&self) -> ProviderId {
            ProviderId::Epic
        }
        fn capabilities(&self) -> crate::provider_core::Capabilities {
            crate::provider_core::Capabilities {
                progress: true,
                ..Default::default()
            }
        }
        fn dispatch(
            &self,
            _: providers::Command<'_>,
        ) -> Result<crate::provider_core::Outcome, String> {
            Ok(crate::provider_core::Outcome::Unavailable)
        }
        fn observe(&self, _: bool) -> Sample {
            Sample {
                rows: vec![Row {
                    appid: "sim".into(),
                    phase: if self.free == 0 {
                        "Failed"
                    } else {
                        "Downloading"
                    }
                    .into(),
                    bytes_downloaded: self.now as u64 * 25_000_000,
                    bytes_to_download: 150_000_000_000,
                    live_at: Some(self.now as i64),
                    ..Default::default()
                }],
                ..Default::default()
            }
        }
    }
    match i {
        0 => format!(
            "{} games normalized and grouped in RAM",
            fixture_library(10_000).len()
        ),
        1 | 4 => {
            let mut adapter = MemoryProvider {
                now: 0,
                free: if i == 4 { 0 } else { 200_000_000_000 },
            };
            let start = Instant::now();
            let mut manager = Manager::default();
            let (prev, _) = adapter.reconcile(&mut manager, adapter.observe(false), &[], start);
            if i == 1 {
                adapter.now = 1
            }
            let (rows, done) = adapter.reconcile(
                &mut manager,
                adapter.observe(false),
                &prev,
                start + Duration::from_secs(1),
            );
            assert!(done.is_empty() && manager.requests.is_empty());
            let r = &rows[0];
            if i == 4 {
                assert!(r.phase == "Failed" && r.speed_bps.is_none() && r.bytes_downloaded == 0);
                "0 B free / failed / 0 retries or installs".into()
            } else {
                assert_eq!(r.speed_bps, Some(25_000_000));
                format!(
                    "{} B / {} B/s / ETA {} s",
                    r.bytes_to_download,
                    r.speed_bps.unwrap(),
                    r.eta_secs.unwrap()
                )
            }
        }
        2 => {
            providers::tests::fake_clock_outage_recovery_retry_and_capability_loss();
            check(2)
        }
        3 => check(6),
        5 => check(9),
        6 => check(7),
        _ => unreachable!(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    One(usize),
    All,
    Failed,
    Legacy,
    Corrected,
    #[cfg(feature = "simulation")]
    Simulation(usize),
}

pub fn selected(plan: Plan, history: &[Run]) -> Vec<Plan> {
    match plan {
        Plan::All => (0..OFFLINE)
            .map(Plan::One)
            .chain([Plan::Corrected])
            .collect(),
        Plan::Failed => selected(Plan::All, &[])
            .into_iter()
            .filter(|p| {
                let id = match p {
                    Plan::One(i) => CASES[*i].0,
                    _ => REUNION,
                };
                history
                    .iter()
                    .rev()
                    .find(|r| r.case == id)
                    .is_some_and(|r| !r.passed)
            })
            .collect(),
        Plan::One(i) if i >= OFFLINE => vec![],
        #[cfg(feature = "simulation")]
        Plan::Simulation(i) if i >= SIM.len() => vec![],
        single => vec![single],
    }
}

pub fn execute(session: u64, plans: Vec<Plan>, client: String) -> Vec<Run> {
    let mut results = Vec::new();
    for plan in plans {
        let case = match plan {
            Plan::One(i) if i < OFFLINE => CASES[i].0,
            Plan::Corrected | Plan::Legacy => REUNION,
            #[cfg(feature = "simulation")]
            Plan::Simulation(i) if i < SIM.len() => SIM[i].0,
            _ => continue,
        };
        let start = Instant::now();
        let at = chrono::Local::now().format("%F %T").to_string();
        let (passed, actual) = std::panic::catch_unwind(|| match plan {
            Plan::Legacy | Plan::Corrected => replay(plan == Plan::Legacy),
            Plan::One(i) => (true, check(i)),
            #[cfg(feature = "simulation")]
            Plan::Simulation(i) => (true, simulate(i)),
            _ => unreachable!(),
        })
        .unwrap_or_else(|_| {
            (
                false,
                "Fixture assertion failed. Run the matching workspace test for details.".into(),
            )
        });
        let ms = start.elapsed().as_millis() as u64;
        let op = events::result(session, case, passed, ms, &actual);
        results.push(Run {
            case,
            passed,
            actual,
            ms,
            at,
            op,
            build: build(),
            client: client.clone(),
        });
    }
    results
}
