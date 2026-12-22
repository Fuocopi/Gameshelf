use super::*;
use crate::{
    downloads::{actions, Action},
    gamepad::NavButton,
    model::{ActiveModal, DownloadSnapshot, UiConfig},
};

fn fixture() -> (GameshelfApp, Game) {
    let mut app = crate::test_app();
    app.config.stores.epic = true;
    app.config.audio.sound_enabled = false;
    app.config.steam.enabled = false;
    let mut g = app.games[0].clone();
    g.id = "epic-32".into();
    g.title = "Test title".into();
    g.source = GameSource::Epic;
    g.appid = Some("32".into());
    g.launch_args = Some("n:c:32".into());
    g.exe_path = None;
    g.installed = false;
    app.games.push(g.clone());
    (app, g)
}

#[test]
fn cancel_is_default_and_offline_cannot_enqueue() {
    for l in [Lang::En, Lang::It] {
        let (mut app, g) = fixture();
        app.config.language = l;
        app.epic_prompt(&g, false);
        assert_eq!(app.dialog_focus_idx, 0);
        let dlg = app.active_dialog.as_ref().unwrap();
        assert_eq!(dlg.title, g.title);
        assert!(dlg.bullets.iter().any(|b| b.1.contains("WinGet")));
        assert!(matches!(
            dlg.extra_action,
            Some(DialogAction::Epic(_, _, Work::Website))
        ));
        assert!(matches!(
            dlg.primary_action,
            Some(DialogAction::Epic(_, _, Work::Setup))
        ));
        drop(app.handle_nav(NavButton::Confirm));
        assert!(app.active_dialog.is_none());
        assert!(app.config.ui.pending_launcher_installs.is_empty());
        app.epic_prompt(&g, true);
        assert!(matches!(
            app.active_dialog.as_ref().unwrap().primary_action,
            Some(DialogAction::Epic(_, _, Work::Game))
        ));
        net::with_offline(|| {
            drop(app.update(Message::TriggerDialogPrimary));
            assert_eq!(epic::perform(Work::Setup, &g, &app.config), Status::Offline);
        });
        assert!(app.config.ui.pending_launcher_installs.is_empty() && app.epic.busy.is_none());
    }
}

#[test]
fn queued_request_survives_reboot_and_deduplicates_before_dispatch() {
    let (mut app, g) = fixture();
    // Drop every task before polling. No worker runs against the real machine.
    drop(app.start_epic(g.id.clone(), Some("wrong".into()), Work::Setup));
    assert!(app.epic.busy.is_none());
    drop(app.start_epic(g.id.clone(), g.appid.clone(), Work::Setup));
    drop(app.start_epic(g.id.clone(), g.appid.clone(), Work::Setup));
    assert_eq!(app.epic.serial, 1);
    assert_eq!(app.config.ui.pending_launcher_installs.len(), 1);
    drop(app.finish_epic(0, Status::Ready));
    assert!(app.epic.running(&g.id));
    drop(app.finish_epic(1, Status::Denied));
    assert!(matches!(
        app.active_dialog.as_ref().unwrap().primary_action,
        Some(DialogAction::Epic(_, _, Work::Website))
    ));
    let serialized = serde_json::to_string(&app.config.ui).unwrap();
    let (mut resumed, _) = fixture();
    resumed.config.ui = serde_json::from_str::<UiConfig>(&serialized).unwrap();
    resumed.restore_epic_cards();
    assert!(resumed.active_downloads.is_empty() && resumed.epic.busy.is_none());
    assert_eq!(resumed.config.ui.pending_launcher_installs.len(), 1);
    drop(resumed.start_epic(g.id.clone(), g.appid.clone(), Work::Setup));
    drop(resumed.finish_epic(1, Status::Ready));
    assert_eq!(resumed.config.ui.pending_launcher_installs.len(), 1);
    assert!(resumed.active_downloads.is_empty());
    drop(resumed.start_epic(g.id.clone(), g.appid.clone(), Work::Game));
    drop(resumed.finish_epic(2, Status::Handoff));
    drop(resumed.finish_epic(2, Status::Handoff));
    drop(resumed.start_epic(g.id.clone(), g.appid.clone(), Work::Game));
    assert_eq!(resumed.epic.serial, 2);
    assert!(resumed.config.ui.pending_launcher_installs.is_empty());
    assert_eq!(resumed.config.ui.epic_handoffs.len(), 1);
    let (mut reopened, _) = fixture();
    reopened.config.ui =
        serde_json::from_str(&serde_json::to_string(&resumed.config.ui).unwrap()).unwrap();
    reopened.restore_epic_cards();
    reopened.restore_epic_cards();
    assert_eq!(reopened.active_downloads.len(), 1);
    assert!(reopened.epic.busy.is_none());
    let key = reopened.active_downloads[0].job();
    drop(reopened.download_action(key, Action::Dismiss));
    reopened.restore_epic_cards();
    assert!(reopened.config.ui.epic_handoffs.is_empty() && reopened.active_downloads.is_empty());
}

#[test]
fn simultaneous_steam_transfer_keeps_its_progress_during_epic_install_and_removal() {
    let (mut app, g) = fixture();
    app.config.ui.epic_handoffs.push(request(&g));
    app.active_downloads.push(DownloadSnapshot {
        provider: ProviderId::Steam,
        appid: "32".into(),
        game_id: "steam-32".into(),
        bytes_downloaded: 9123,
        bytes_to_download: 10000,
        speed_bps: Some(4321),
        phase: "Downloading".into(),
        ..Default::default()
    });
    app.restore_epic_cards();
    app.active_modal = ActiveModal::None;
    drop(app.observe_epic());
    assert!(!app.epic.checking);
    app.active_modal = ActiveModal::Downloads;
    drop(app.observe_epic());
    assert!(app.epic.checking);
    drop(app.apply_epic_observation(0, vec![("32".into(), false)]));
    let row = &app.active_downloads[1];
    assert_eq!(row.phase, "EpicInstalling");
    assert_eq!(
        (row.speed_bps, row.bytes_to_download, row.eta_secs),
        (None, 0, None)
    );
    assert_eq!(actions(row), vec![Action::Check, Action::Manage, Action::Dismiss]);
    for l in [Lang::En, Lang::It] {
        app.config.language = l;
        drop(crate::ui::downloads::view(&app));
    }
    app.reconcile_epic_cards();
    assert!(app.completed_downloads.is_empty());
    app.games.last_mut().unwrap().installed = true;
    app.reconcile_epic_cards();
    app.reconcile_epic_cards();
    assert_eq!(app.completed_downloads.len(), 1);
    assert_eq!(app.completed_downloads[0].game_id, g.id);
    assert_eq!(app.completed_downloads[0].transferred, None);
    assert_eq!(app.active_downloads.len(), 1);
    assert!(app.config.ui.epic_handoffs.is_empty());
    app.games.last_mut().unwrap().installed = false;
    app.reconcile_epic_cards();
    assert!(app.completed_downloads.is_empty());
    let steam = &app.active_downloads[0];
    assert_eq!(
        (steam.provider, steam.bytes_downloaded, steam.speed_bps),
        (ProviderId::Steam, 9123, Some(4321))
    );
    assert!(app.downloads.requests.is_empty());
}

#[test]
fn epic_protocol_uses_a_matching_triple_or_the_library() {
    let uri = |target| launcher::store_install_uri(GameSource::Epic, Some("32"), target);
    assert_eq!(
        uri(Some("a:b:32")).as_deref(),
        Some("com.epicgames.launcher://apps/a%3Ab%3A32?action=installer")
    );
    for target in [None, Some("missing"), Some("a:b:33"), Some("a::32")] {
        assert_eq!(
            uri(target).as_deref(),
            Some("com.epicgames.launcher://library")
        );
    }
    assert!(uri(Some("a:b:32?launch=true")).is_none());
}
