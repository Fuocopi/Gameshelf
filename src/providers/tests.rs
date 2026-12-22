use super::*;
use crate::downloads::actions;
#[cfg(test)]
use crate::{model::CustomGameConfig, scanners};
use std::time::Duration;

struct Fake {
    rows: Vec<DownloadSnapshot>,
    progress: bool,
}
impl Provider for Fake {
    fn id(&self) -> ProviderId {
        ProviderId::Epic
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            progress: self.progress,
            ..Default::default()
        }
    }
    fn dispatch(&self, _: Command<'_>) -> Result<Outcome, String> {
        Ok(Outcome::Unavailable)
    }
    fn observe(&self, _: bool) -> Sample {
        Sample {
            rows: self.rows.clone(),
            ..Default::default()
        }
    }
}
const MIB: u64 = 1024 * 1024;
fn row(seq: i64, mb: u64) -> DownloadSnapshot {
    DownloadSnapshot {
        appid: "42".into(),
        title: "Fixture".into(),
        phase: "Downloading".into(),
        bytes_to_download: 120 * MIB,
        bytes_downloaded: mb * MIB,
        live_at: Some(seq),
        ..Default::default()
    }
}
pub(crate) fn mixed_jobs(manager: &mut Manager) -> Vec<DownloadSnapshot> {
    let now = Instant::now();
    let desktop = Desktop(&SteamConfig {
        enabled: true,
        ..Default::default()
    });
    let fake = Fake {
        rows: vec![row(10, 1)],
        progress: true,
    };
    let (both, _) = desktop.reconcile(
        manager,
        Sample {
            rows: vec![row(10, 5)],
            ..Default::default()
        },
        &[],
        now,
    );
    let (both, _) = fake.reconcile(manager, fake.observe(false), &both, now);
    both
}

#[cfg_attr(test, test)]
pub(crate) fn d07_bad_steam_observation_does_not_stall_a_second_source() {
    let mut m = Manager::default();
    let both = mixed_jobs(&mut m);
    let now = Instant::now();
    let desktop = Desktop(&SteamConfig {
        enabled: true,
        ..Default::default()
    });
    let mut sample = Sample {
        rows: vec![row(11, 6)],
        ..Default::default()
    };
    steam::apply_status("AppID 42: broken download ]\ninvalid", &mut sample.rows, 11);
    let (both, complete) = desktop.reconcile(&mut m, sample, &both, now);
    assert!(complete.is_empty() && m.requests.is_empty());
    assert_eq!(both[0].bytes_downloaded, 6 * MIB);
    let fake = Fake {
        rows: vec![row(11, 5)],
        progress: true,
    };
    let (both, _) = fake.reconcile(
        &mut m,
        fake.observe(false),
        &both,
        now + Duration::from_secs(1),
    );
    assert_eq!(both.len(), 2);
    assert_eq!(both[0].provider, ProviderId::Epic);
    assert!(both[0].speed_bps.is_some());
    assert!(actions(&both[0]).is_empty());
    assert_eq!(both[1].provider, ProviderId::Steam);
    assert_ne!(both[0].job(), both[1].job());
    assert_eq!(both[1].bytes_downloaded, 6 * MIB);
}

#[cfg_attr(test, test)]
pub(crate) fn fake_clock_outage_recovery_retry_and_capability_loss() {
    let mut m = Manager::default();
    let mut jobs = vec![];
    let now = Instant::now();
    let mut tick = |s, rows, progress| {
        let p = Fake { rows, progress };
        let (next, done) = p.reconcile(
            &mut m,
            p.observe(false),
            &jobs,
            now + Duration::from_secs(s),
        );
        assert!(done.is_empty());
        jobs = next;
        assert_eq!(jobs.len(), 1);
        jobs[0].clone()
    };
    tick(0, vec![row(0, 0)], true);
    let r = tick(1, vec![row(1, 4), row(1, 4), row(0, 80)], true);
    assert_eq!((r.speed_bps, r.peak_bps), (Some(4 * MIB), Some(4 * MIB)));
    assert_eq!(tick(4, vec![row(1, 4)], true).stale_secs, 3);
    let stale = tick(80, vec![row(1, 4)], true);
    assert_eq!((stale.stale_secs, stale.speed_bps), (79, None));
    assert!(tick(81, vec![row(81, 8)], true).speed_bps.is_none());
    assert_eq!(tick(82, vec![row(82, 12)], true).speed_bps, Some(4 * MIB));
    let mut new = row(1, 1);
    new.generation = 2;
    let r = tick(83, vec![new.clone(), row(90, 120)], true);
    assert_eq!(
        (r.generation, r.bytes_downloaded, r.peak_bps),
        (2, MIB, None)
    );
    let r = tick(84, vec![row(90, 120)], false);
    assert_eq!(
        (
            r.phase.as_str(),
            r.bytes_to_download,
            r.speed_bps,
            r.peak_bps
        ),
        ("Handoff", 0, None, None)
    );
    assert_eq!(actions(&r), vec![crate::downloads::Action::Dismiss]);
}

#[test]
fn local_fixture_child() {
    std::thread::sleep(Duration::from_millis(25));
}

#[test]
fn u4_manual_and_discovered_process_lifecycle() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("gs-m3-u4-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    // Only the dedicated harmless test runs in the child. No game or store account required.
    let path = dir.join("orbit.exe");
    let exe = std::env::current_exe().unwrap();
    fs::hard_link(&exe, &path)
        .or_else(|_| fs::copy(&exe, &path).map(|_| ()))
        .unwrap();
    let args = "--exact providers::tests::local_fixture_child";
    let candidates = scanners::pc_scan::fixture_candidate(&path, args);
    assert_eq!(candidates.len(), 1);
    let candidate = &candidates[0];
    assert!(candidate.selected);
    let provider = Registered(GameSource::Custom);
    let mut cfg = AppConfig::default();
    cfg.custom_games = vec![
        CustomGameConfig {
            id: "manual".into(),
            title: "Orbit Fixture".into(),
            exe: exe.display().to_string(),
            args: args.into(),
            source: GameSource::Custom,
            ..Default::default()
        },
        CustomGameConfig {
            id: candidate.id.clone(),
            title: candidate.title.clone(),
            exe: candidate.exe_path.clone(),
            args: candidate.args.clone(),
            source: GameSource::Custom,
            ..Default::default()
        },
    ];
    let mut games = scanners::stores::build_custom_games(&cfg);
    scanners::normalize_library(&mut games, &cfg);
    assert_eq!(games.len(), 2);
    assert_ne!(application(&games[0]), application(&games[1]));
    for game in &games {
        assert_eq!(evidence(game), Evidence::Installed);
        assert!(for_game(game).observe_process);
        assert_eq!(
            provider
                .dispatch(Command::Remove { game, config: &cfg })
                .unwrap(),
            Outcome::Unavailable
        );
        let mut events = vec![];
        let launch = provider
            .dispatch(Command::Launch {
                game,
                config: &cfg,
                emit: &mut |ev| events.push(ev),
            })
            .unwrap();
        assert_eq!(launch, Outcome::Accepted);
        assert!(matches!(events.first(),Some(LaunchUpdate::Started{pid:Some(pid)}) if *pid>0));
        assert!(
            matches!(events.last(),Some(LaunchUpdate::GameExited{game_id,..}) if game_id==&game.id)
        );
    }
    fs::remove_file(&path).unwrap();
    fs::remove_dir(&dir).unwrap();
    let missing = scanners::stores::build_custom_games(&cfg).pop().unwrap();
    assert_eq!(evidence(&missing), Evidence::MissingPath);
    assert_eq!(for_game(&missing).launch, Support::Unavailable);
    assert_eq!(missing.id, games[1].id);
}
