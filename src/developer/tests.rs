use super::*;
use crate::{
    download_trace as trace,
    model::{DownloadSnapshot as Row, Lang},
};
use std::sync::Mutex;
use std::time::Instant;
static SINGLE: Mutex<()> = Mutex::new(());
fn start() -> GameshelfApp {
    let mut app = crate::test_app();
    app.tools.enabled = true;
    app.tools.main = Some(window::Id::unique());
    app.tools.begin(window::Id::unique(), None);
    app
}
#[test]
fn dev01_click_to_view_uses_one_operation() {
    let _guard = SINGLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = start();
    let id = "47474747";
    let req = crate::downloads::Request {
        title: "Private".into(),
        root: "Private".into(),
        desktop: false,
        start: false,
        since: Instant::now(),
    };
    drop(app.request_client_install(id.into(), req, true)); // Never execute the effect.
    trace::event("install", id);
    trace::event("sent", id);
    trace::event("gameshelf-front", "");
    let mut row = Row {
        appid: id.into(),
        phase: "Downloading".into(),
        bytes_to_download: 1000,
        bytes_downloaded: 500,
        ..Default::default()
    };
    trace::sample(&mut row);
    let sample = crate::downloads::Sample {
        rows: vec![row],
        ..Default::default()
    };
    drop(app.apply_downloads(sample));
    drop(crate::ui::downloads::view(&app));
    drop(crate::ui::downloads::view(&app));
    app.tools.refresh();
    let op = app
        .tools
        .rows
        .iter()
        .find(|r| r.job == Some(47474747) && r.text.starts_with("click"))
        .unwrap()
        .op;
    app.tools.open_trace(op);
    let lines = app.tools.selection();
    for s in [
        "click",
        "install",
        "sent",
        "gameshelf-front",
        "source",
        "worker=",
        "view=",
    ] {
        assert!(lines.contains(s), "{s} missing")
    }
    assert_eq!(lines.matches("view=").count(), 1);
    assert!(!lines.contains("Private"));
}
#[test]
fn dev02_reunion_failure_and_rerun_are_separate_from_windows_cases() {
    let _guard = SINGLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = start();
    let session = app.tools.session;
    let results = cases::execute(session, vec![Plan::Legacy], "?".to_string());
    assert!(!results[0].passed);
    let op = results[0].op;
    drop(app.tools_update(Action::Finished(session, Some(results))));
    drop(app.tools_update(Action::Trace(op)));
    assert!(app.tools.selection().contains("FAIL"));
    let reruns = cases::selected(Plan::Failed, &app.tools.history);
    assert_eq!(reruns, vec![Plan::Corrected]);
    let results = cases::execute(session, reruns, "?".to_string());
    assert!(results[0].passed);
    assert_ne!(op, results[0].op);
    drop(app.tools_update(Action::Finished(session, Some(results))));
    drop(app.tools_update(Action::Finished(session, None)));
    assert_eq!(app.tools.history.len(), 2);
    assert!(app.tools.history.last().unwrap().passed);
    let offline = cases::execute(session, cases::selected(Plan::All, &[]), "?".to_string());
    assert_eq!(offline.len(), 13);
    for r in offline {
        assert!(r.passed, "{}", r.case);
        assert!(!r.case.starts_with('W'))
    }
    for i in cases::OFFLINE..cases::LIVE {
        assert!(cases::selected(Plan::One(i), &[]).is_empty())
    }
}
#[test]
fn dev03_redact_before_history_selection_and_export() {
    let _guard = SINGLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = start();
    for unsafe_input in [
        "secret-test",
        "token=fake",
        "Guard 12345",
        r"C:\Users\Private\Games",
        "https://example.test/a?password=example",
    ] {
        trace::event("click", unsafe_input);
        let mut row = Row {
            appid: "100".into(),
            phase: unsafe_input.into(),
            profile: unsafe_input.into(),
            library: unsafe_input.into(),
            ..Default::default()
        };
        trace::sample(&mut row);
        drop(events::Ticket::start(
            unsafe_input,
            unsafe_input,
            unsafe_input,
        ));
        app.tools.refresh();
        let data = app.tools.selection();
        assert!(!data.contains(unsafe_input));
        assert!(app
            .tools
            .rows
            .iter()
            .all(|e| !e.text.contains(unsafe_input)));
    }
    let mut ticket = events::Ticket::start("api.github.com", "github", "GET").unwrap();
    ticket.status = 200;
    ticket.complete = true;
    ticket.bytes = 42;
    drop(ticket);
    app.tools.refresh();
    app.tools.selected.insert(app.tools.rows[0].key);
    assert!(app.tools.selection().contains("42 B"));
    assert_eq!(app.tools.selection().lines().count(), 1);
    drop(app.tools_update(Action::Pause));
    let before = app.tools.selection();
    for _ in 0..1800 {
        trace::event("probe", "100");
    }
    drop(app.tools_update(Action::Tick));
    assert_eq!(before, app.tools.selection());
    drop(app.tools_update(Action::Pause));
    assert!(app.tools.rows.len() <= 768);
    assert!(
        app.tools
            .rows
            .iter()
            .map(|r| std::mem::size_of_val(r) + r.text.capacity())
            .sum::<usize>()
            <= 192 * 1024
    );
    assert!(app.tools.selected.is_empty());
}
#[cfg(feature = "simulation")]
#[test]
fn dev04_simulations_have_no_external_effects() {
    let _guard = SINGLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = start();
    app.active_downloads = crate::providers::tests::mixed_jobs(&mut app.downloads);
    let snapshot = |a: &GameshelfApp| {
        (
            format!("{:?}", a.config),
            format!("{:?}", a.games),
            format!("{:?}", a.active_downloads),
        )
    };
    let before = snapshot(&app);
    let session = app.tools.session;
    for i in 0..cases::SIM.len() {
        let mut result = cases::execute(session, vec![Plan::Simulation(i)], "?".into());
        let r = result.pop().unwrap();
        assert!(r.passed, "{}", r.case);
        drop(app.tools_update(Action::Finished(session, Some(vec![r]))));
        assert_eq!(snapshot(&app), before);
    }
    assert!(events::snapshot(session)
        .iter()
        .all(|e| e.group == "Test" || e.group == "Steam"));
}
#[test]
fn dev05_ten_window_sessions_isolate_input_and_release_observers() {
    let _guard = SINGLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = crate::test_app();
    let main = window::Id::unique();
    app.tools.main = Some(main);
    let size = app.window_size;
    drop(app.tools_update(Action::Open));
    assert!(app.tools.window.is_none());
    drop(app.tools_update(Action::Enable));
    for n in 0..10 {
        let id = window::Id::unique();
        app.tools
            .begin(id, Some(std::path::PathBuf::from("fixture")));
        let session = app.tools.session;
        drop(app.tools_update(Action::Open));
        assert!(app.tools.is_window(id));
        let alive = app.tools.observer.as_ref().unwrap().alive.clone();
        drop(app.tools_update(Action::Window(
            id,
            window::Event::Resized(iced::Size::new(1070., 580.)),
        )));
        assert_eq!(app.window_size, size);
        drop(app.tools_update(Action::Window(id, window::Event::Focused)));
        drop(app.update(Message::Gamepad(GamepadMsg::Nav(NavButton::NextTab))));
        assert_eq!(app.tools.page, Page::Tests);
        app.config.language = if n % 2 == 0 { Lang::En } else { Lang::It };
        for &p in PAGES {
            drop(app.tools_update(Action::Page(p)));
            drop(app.window_view(id));
        }
        #[cfg(feature = "profiling")]
        {
            app.tools.switch(Page::Performance);
            assert!(app.tools.perf.is_some());
            app.tools.switch(Page::Console);
            assert!(app.tools.perf.is_none());
        }
        drop(app.tools_update(Action::Close));
        assert!(!alive.load(Ordering::Acquire));
        assert!(app.tools.window.is_none() && app.tools.observer.is_none());
        assert!(events::snapshot(session).is_empty());
        assert!(!app.downloads.scanning);
    }
}

#[test]
fn recorded_timing_is_independent_of_live_runs_and_has_no_invented_worker_times() {
    use super::trace::{Capture, End};
    let c = Capture::replay();
    assert_eq!(c.end, Some(End::Replay));
    assert_eq!((c.samples(), c.fresh, c.longest), (119, 119, 133734));
    let [gap, delivery, card, total] = c.metrics();
    assert_eq!(
        (gap.n, gap.median, gap.p95, gap.max),
        (118, 1141, 1211, 1218)
    );
    assert_eq!((total.n, total.p95, total.max), (119, 1, 1));
    assert_eq!((delivery.n, card.n), (0, 0));
    let report = c.report("unrelated-version");
    assert!(!report.contains("install_attempts") && !report.contains("focus_observer"));
    assert!(report.contains("REPLAY Reunion M1") && !report.contains("unrelated-version"));
    assert!(report.contains("source_to_receive\t0\t-\t-\t-"));
}

#[test]
fn captured_timing_excludes_duplicate_counters_and_pairs_exact_sample_ids() {
    use super::trace::{Capture, End, Mode};
    let mut c = Capture::new(Mode::NextClick, 3, true, 20);
    let mut row = Row {
        appid: "3".into(),
        phase: "Downloading".into(),
        live_at: Some(10),
        title: "Private".into(),
        library: r"C:\Users\Private".into(),
        bytes_downloaded: 1200,
        bytes_to_download: 8000,
        ..Default::default()
    };
    c.event(25, 2, 5, "click", 0, None);
    c.focus("steam-front", 27);
    c.event(40, 3, 5, "source", 1, Some(&row));
    assert!(c.waiting() && c.front.count == 0 && c.samples() == 0);
    c.event(50, 3, 6, "click", 0, None);
    c.event(60, 3, 6, "install", 0, None);
    c.event(65, 3, 6, "probe", 0, None);
    c.focus("steam-front", 75);
    c.focus("steam-dialog", 80);
    c.focus("steam-visible", 90);
    assert_eq!(
        (
            c.dispatches,
            c.install,
            c.front.first,
            c.dialog.first,
            c.visible.first
        ),
        (1, Some(10), Some(25), Some(30), Some(40))
    );
    c.event(100, 3, 6, "source", 10, Some(&row));
    c.event(110, 3, 6, "receive", 10, Some(&row));
    c.event(130, 3, 6, "source", 11, Some(&row));
    c.event(140, 3, 6, "receive", 11, Some(&row));
    c.event(150, 3, 6, "view", 10, Some(&row));
    c.event(151, 3, 6, "view", 10, Some(&row));
    c.event(152, 3, 6, "view", 999, Some(&row));
    c.event(160, 3, 6, "view", 11, Some(&row));
    row.bytes_downloaded += 1;
    row.live_at = Some(9);
    c.event(190, 3, 6, "source", 12, Some(&row));
    row.live_at = Some(12);
    c.event(4110, 3, 6, "source", 13, Some(&row));
    assert_eq!(
        (c.fresh, c.old, c.repeated, c.gaps_over_three),
        (2, 1, 1, 1)
    );
    let [gap, worker, card, total] = c.metrics();
    assert_eq!((gap.n, gap.max), (1, 4010));
    assert_eq!((c.longest, c.breaks), (0, 1));
    assert_eq!(
        (worker.n, worker.p95, card.p95, total.n, total.max),
        (2, 10, 40, 2, 50)
    );
    row.paused = true;
    c.event(4200, 3, 6, "source", 14, Some(&row));
    row.paused = false;
    c.event(55000, 3, 6, "source", 15, Some(&row));
    assert_eq!(c.metrics()[0].n, 1);
    row.bytes_to_download += 1;
    c.event(56000, 3, 6, "source", 16, Some(&row));
    assert_eq!(c.breaks, 3);
    c.event(57000, 3, 7, "click", 0, None);
    c.event(57200, 3, 7, "source", 17, Some(&row));
    assert_eq!(c.end, Some(End::NextAttempt));
    assert_eq!(c.samples(), 7);
    let report = c.report("token=secret");
    for secret in ["Private", "secret", "token=", r"C:\Users"] {
        assert!(!report.contains(secret));
    }
}

#[test]
fn bounded_capture_stops_without_a_phantom_result() {
    use super::trace::{Capture, End, Mode};
    let mut c = Capture::new(Mode::Transfer, 3, false, 0);
    let row = Row {
        phase: "Downloading".into(),
        ..Default::default()
    };
    for n in 1..=600 {
        c.event(n, 3, 1, "source", n, Some(&row));
    }
    assert_eq!(c.samples(), 512);
    assert_eq!(c.end, Some(End::Capacity));
    assert_eq!(c.metrics()[0].n, 0);
    assert_eq!(c.metrics()[3].n, 0);
    assert_eq!(c.longest, 0);
}

#[test]
fn watch_is_scoped_read_only_and_survives_replay_and_console_eviction() {
    let _guard = SINGLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = start();
    let mut target = app.games[1].clone();
    target.installed = false;
    target.title = "Private".into();
    target.id = "steam-46464646".into();
    target.appid = Some("46464646".into());
    app.shelves[0].games = vec![target];
    app.active_shelf_idx = 0;
    app.selected_game_idx = 0;
    app.config.steam.enabled = true;
    let cmd = Action::Watch {
        app: 46464646,
        active: false,
    };
    crate::net::with_offline(|| drop(app.tools_update(cmd.clone())));
    assert!(app.tools.capture.is_none());
    drop(app.tools_update(Action::Watch {
        app: 777,
        active: false,
    }));
    assert!(app.tools.capture.is_none());
    if !crate::net::offline() {
        drop(app.tools_update(cmd));
        assert!(app.tools.capture.as_ref().unwrap().waiting());
    } else {
        assert!(events::watch(
            app.tools.session,
            super::trace::Mode::NextClick,
            46464646,
            false
        ));
    }
    let id = "46464646";
    trace::event("click", id);
    trace::event("install", id);
    let mut row = Row {
        appid: id.into(),
        phase: "Downloading".into(),
        bytes_downloaded: 1,
        bytes_to_download: 100,
        ..Default::default()
    };
    trace::sample(&mut row);
    trace::observe("receive", &row);
    let first = row.clone();
    row.bytes_downloaded += 1;
    trace::sample(&mut row);
    trace::observe("receive", &row);
    trace::observe("view", &first);
    trace::observe("view", &row);
    drop(app.tools_update(Action::ShowReplay(true)));
    assert_eq!(app.tools.trace_data().unwrap().fresh, 119);
    for _ in 0..800 {
        trace::event("probe", "3434");
    }
    drop(app.tools_update(Action::ShowReplay(false)));
    drop(app.tools_update(Action::EndWatch));
    let c = app.tools.trace_data().unwrap();
    assert_eq!((c.samples(), c.metrics()[3].n), (2, 2));
    assert!(!c.report("?").contains("Private"));
    assert!(app.active_downloads.is_empty() && app.downloads.requests.is_empty());
    assert!(app.tools.history.is_empty());
    for lang in [Lang::En, Lang::It] {
        app.config.language = lang;
        drop(app.window_view(app.tools.window.unwrap()));
    }
    drop(app.tools_update(Action::Close));
    assert!(app.tools.trace_data().is_none());
}
