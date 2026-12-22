//! Epic controls sign-in, storage, download and removal. A URI invocation is
//! a handoff, never evidence of bytes transferred or successful installation.
use super::{dispatch, Command};
use crate::{
    i18n::t,
    launcher,
    model::{AppConfig, Game, GameSource, Lang},
    net,
    platform::epic as windows,
    scanners::stores,
};
use std::{
    os::windows::process::CommandExt,
    process::{Command as Process, Stdio},
    time::{Duration, Instant},
};

const SOURCE: [&str; 5] = [
    "--id",
    "EpicGames.EpicGamesLauncher",
    "--exact",
    "--source",
    "winget",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Setup,
    Website,
    Game,
    Remove,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultState {
    Ready,
    Manual,
    Handoff,
    Library,
    Installed,
    Manage,
    NoWinget,
    Canceled,
    Denied,
    Integrity,
    Restart,
    Interrupted,
    Unverified,
    Failed,
    Offline,
    TimedOut,
}
impl ResultState {
    pub fn label(self, l: Lang) -> &'static str {
        use ResultState::*;
        match self {
            Ready => t(
                l,
                "Epic verified. Choose Continue to open the game in Epic.",
                "Epic verificato. Seleziona Continua per aprire il gioco in Epic.",
            ),
            Manual => t(
                l,
                "Complete Epic setup, then choose Continue.",
                "Completa la configurazione di Epic e seleziona Continua.",
            ),
            Handoff => t(
                l,
                "Continue in Epic. Check installation after the download.",
                "Continua in Epic. Verifica dopo il download.",
            ),
            Library => t(
                l,
                "Open the game in your Epic library to continue.",
                "Apri il gioco nella libreria Epic per continuare.",
            ),
            Installed => t(
                l,
                "Game found. Refreshing the library.",
                "Gioco trovato. Aggiorno la libreria.",
            ),
            Manage => t(
                l,
                "Finish removal in Epic, then rescan.",
                "Completa la rimozione in Epic e ripeti la scansione.",
            ),
            NoWinget => t(
                l,
                "WinGet is unavailable. Use the official Epic download page.",
                "WinGet non disponibile. Usa la pagina ufficiale di Epic.",
            ),
            Canceled => t(
                l,
                "Setup canceled. The game is still queued.",
                "Installazione annullata. Il gioco resta in coda.",
            ),
            Denied => t(
                l,
                "Windows denied permission for setup.",
                "Windows ha negato il permesso di installazione.",
            ),
            Integrity => t(
                l,
                "Package verification failed. Setup stopped.",
                "Verifica del pacchetto non riuscita. Installazione interrotta.",
            ),
            Restart => t(
                l,
                "Restart Windows and check Epic again.",
                "Riavvia Windows e ricontrolla Epic.",
            ),
            Interrupted => t(
                l,
                "Setup did not finish. Check Epic before trying again.",
                "Installazione incompleta. Controlla Epic prima di riprovare.",
            ),
            Unverified => t(
                l,
                "Epic registration or publisher could not be verified. Repair the launcher.",
                "Registrazione o editore di Epic non verificato. Ripara il launcher.",
            ),
            Failed => t(
                l,
                "Unable to open Epic. Check the launcher and try again.",
                "Impossibile aprire Epic. Controlla il launcher e riprova.",
            ),
            Offline => t(
                l,
                "Epic actions require online mode.",
                "Per usare Epic torna online.",
            ),
            TimedOut => t(
                l,
                "WinGet stopped responding. Check Windows Setup before retrying.",
                "WinGet non risponde. Controlla l'installazione di Windows prima di riprovare.",
            ),
        }
    }
}

fn classify(code: u32) -> Result<(), ResultState> {
    use ResultState::*;
    Err(match code {
        0 => return Ok(()),
        5 | 740 | 0x80070005 | 0x800702e4 | 0x8a150056 => Denied,
        1223 | 1602 | 0x800704c7 | 0x8a15010c | 0x8a150077 => Canceled,
        0x8a150011 | 0x8a15002d => Integrity,
        1641 | 3010 | 0x8a150109 | 0x8a15010a => Restart,
        _ => Interrupted,
    })
}

fn args(install: bool) -> Vec<&'static str> {
    let mut args = vec![if install { "install" } else { "show" }];
    args.extend(SOURCE);
    args.push("--disable-interactivity");
    if install {
        args.push("--interactive");
    }
    args
}
fn winget(install: bool) -> Result<(), ResultState> {
    use ResultState::*;
    let path = windows::winget().ok_or(NoWinget)?;
    let mut child = Process::new(&path)
        .current_dir(path.parent().ok_or(NoWinget)?)
        .args(args(install))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000) // CREATE_NO_WINDOW. The vendor MSI owns approval UI.
        .spawn()
        .map_err(|e| match e.raw_os_error() {
            Some(5 | 740) => Denied,
            Some(1223) => Canceled,
            _ => NoWinget,
        })?;
    let limit = Duration::from_secs(if install { 1800 } else { 45 });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return classify(s.code().ok_or(Interrupted)? as u32),
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(250)),
            _ => {
                // Only reap our WinGet process, never terminate an MSI or Epic.
                if child.kill().is_ok() {
                    let _ = child.wait();
                }
                return Err(TimedOut);
            }
        }
    }
}
fn check() -> Option<ResultState> {
    windows::registration()?;
    Some(if windows::verified_launcher() {
        ResultState::Ready
    } else {
        ResultState::Unverified
    })
}
fn setup(
    mut detect: impl FnMut() -> Option<ResultState>,
    mut invoke: impl FnMut(bool) -> Result<(), ResultState>,
) -> ResultState {
    if let Some(state) = detect() {
        return state;
    }
    if let Err(e) = invoke(false) {
        return e;
    }
    // An external install may have finished during source resolution.
    if let Some(state) = detect() {
        return state;
    }
    if let Err(e) = invoke(true) {
        return e;
    }
    detect().unwrap_or(ResultState::Interrupted)
}

pub(crate) fn perform(work: Work, game: &Game, config: &AppConfig) -> ResultState {
    use ResultState::*;
    if net::offline() || !config.stores.epic {
        return Offline;
    }
    if game.source != GameSource::Epic {
        return Failed;
    }
    if work == Work::Remove {
        if check() != Some(Ready) {
            return Unverified;
        }
        return if dispatch(
            GameSource::Epic,
            &config.steam,
            Command::Remove { game, config },
        )
        .is_ok()
        {
            Manage
        } else {
            Failed
        };
    }
    let observed = stores::epic_status(&config.stores);
    if game.installed
        || observed
            .games
            .iter()
            .any(|g| g.id == game.id || (game.appid.is_some() && g.appid == game.appid))
    {
        return Installed;
    }
    match work {
        Work::Setup => setup(check, winget),
        Work::Website => {
            if launcher::open_launcher_download(GameSource::Epic).is_ok() {
                Manual
            } else {
                Failed
            }
        }
        Work::Game => {
            // An in-flight job must not be requested a second time.
            if game
                .appid
                .as_ref()
                .is_some_and(|id| observed.incomplete.contains(id))
            {
                return Library;
            }
            if check() != Some(Ready) {
                return Unverified;
            }
            let library = launcher::store_install_uri(
                game.source,
                game.appid.as_deref(),
                game.launch_args.as_deref(),
            )
            .is_some_and(|uri| !uri.ends_with("?action=installer"));
            if dispatch(
                GameSource::Epic,
                &config.steam,
                Command::Handoff {
                    game,
                    desktop: false,
                    start: false,
                },
            )
            .is_err()
            {
                return Failed;
            }
            if library {
                Library
            } else {
                Handoff
            }
        }
        Work::Remove => unreachable!(),
    }
}

#[cfg(any(test, feature = "developer"))]
#[cfg_attr(test, test)]
pub(crate) fn canceled_setup_stays_pending() {
    use ResultState::*;
    let mut calls = Vec::new();
    let result = setup(
        || None,
        |install| {
            calls.push(install);
            if install {
                classify(1602)
            } else {
                Ok(())
            }
        },
    );
    assert_eq!((calls, result), (vec![false, true], Canceled));
    assert_eq!(
        setup(|| Some(Ready), |_| panic!("duplicate install")),
        Ready
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ResultState::*;
    #[test]
    #[ignore = "explicit local setup only, may present Windows approval"]
    fn live_launcher_setup() {
        assert!(!net::offline());
        assert_eq!(
            std::env::var("GAMESHELF_EPIC_SETUP").as_deref(),
            Ok("EpicGames.EpicGamesLauncher")
        );
        let state = setup(check, |install| {
            let result = winget(install);
            println!(
                "WinGet {} {result:?}",
                if install { "install" } else { "show" }
            );
            result
        });
        assert_eq!(state, Ready);
    }
    #[test]
    #[ignore = "explicit Epic handoff for a previously selected product, opens Epic UI"]
    fn live_game_handoff() {
        assert!(!net::offline());
        let id = std::env::var("GAMESHELF_EPIC_TEST_GAME").expect("select a product id");
        let catalog = std::env::var_os("GAMESHELF_EPIC_TEST_CATALOG").expect("select owned.json");
        let raw = std::fs::read_to_string(catalog).unwrap();
        let config = AppConfig::default();
        let game = stores::epic_owned_rows(&raw, &Default::default())
            .into_iter()
            .find(|g| g.appid.as_ref() == Some(&id))
            .expect("not in Epic catalog");
        assert!(windows::verified_launcher());
        assert!(launcher::store_install_uri(
            game.source,
            game.appid.as_deref(),
            game.launch_args.as_deref()
        )
        .is_some_and(|uri| uri.ends_with("?action=installer")));
        let result = perform(Work::Game, &game, &config);
        println!("Epic installer options, dispatch only: {result:?}");
        assert!(matches!(result, Handoff | Installed));
    }
    #[test]
    fn exact_package_only() {
        assert_eq!(
            args(false),
            [
                "show",
                "--id",
                "EpicGames.EpicGamesLauncher",
                "--exact",
                "--source",
                "winget",
                "--disable-interactivity"
            ]
        );
        assert_eq!(
            args(true),
            [
                "install",
                "--id",
                "EpicGames.EpicGamesLauncher",
                "--exact",
                "--source",
                "winget",
                "--disable-interactivity",
                "--interactive"
            ]
        );
    }
    #[test]
    fn setup_checks_both_sides_of_install() {
        for expected in [Ready, Unverified] {
            assert_eq!(
                setup(|| Some(expected), |_| panic!("unexpected invocation")),
                expected
            );
        }
        let mut calls = Vec::new();
        let mut checks = [None, None, Some(Ready)].into_iter();
        assert_eq!(
            setup(
                || checks.next().unwrap(),
                |install| {
                    calls.push(install);
                    Ok(())
                }
            ),
            Ready
        );
        assert_eq!(calls, [false, true]);
        assert_eq!(setup(|| None, |_| Ok(())), Interrupted);
        let mut checks = [None, Some(Ready)].into_iter();
        assert_eq!(
            setup(
                || checks.next().unwrap(),
                |install| {
                    assert!(!install);
                    Ok(())
                }
            ),
            Ready
        );
        assert_eq!(
            setup(
                || None,
                |install| {
                    assert!(!install);
                    Err(NoWinget)
                }
            ),
            NoWinget
        );
    }
    #[test]
    fn failed_install_never_returns_ready_or_retries() {
        for (code, expected) in [
            (0x8a150011, Integrity),
            (1223, Canceled),
            (0x80070005, Denied),
            (3010, Restart),
            (1601, Interrupted),
            (0x8a15010c, Canceled),
        ] {
            let mut count = 0;
            assert_eq!(
                setup(
                    || None,
                    |install| {
                        if install {
                            count += 1;
                            classify(code)
                        } else {
                            Ok(())
                        }
                    }
                ),
                expected
            );
            assert_eq!(count, 1);
        }
    }
}
