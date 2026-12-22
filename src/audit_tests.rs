//! Explicit, single-process diagnostic. Never runs as part of the offline suite.
//! Only synthetic public titles and a clean, temporary Gameshelf profile.
use super::*;
use iced::futures::StreamExt;
use std::time::{Duration, Instant};

async fn drain(app: &mut GameshelfApp, job: iced::Task<Message>) {
    let mut pending = vec![job];
    let mut count = 0;
    while let Some(task) = pending.pop() {
        let Some(mut actions) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        while let Some(action) = actions.next().await {
            if let iced_runtime::Action::Output(msg) = action {
                pending.push(app.update(msg));
                count += 1;
                assert!(count < 1000);
            }
        }
    }
}

#[test]
#[ignore = "Explicit diagnostic with a dedicated profile and optional public HTTP, see docs/M2.md"]
fn isolated_profile() {
    assert!(std::env::args().any(|a| a == "--exact"));
    let offline = match std::env::var("GAMESHELF_AUDIT").as_deref() {
        Ok("offline") => true,
        Ok("online") => false,
        _ => panic!("select online or offline"),
    };
    let dir = std::env::temp_dir().join(format!(
        "gs-m2-test-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    std::fs::create_dir(&dir).unwrap();
    storage::set_audit_profile(dir.clone());
    let file = dir.join("network.tsv");
    net::start_audit(&file, offline);
    let mut cfg:AppConfig=serde_json::from_value(serde_json::json!({
        "steam":{"enabled":false},
        "stores":{"epic":false,"gog":false,"ubisoft":false,"ea":false,"xbox":false,"minecraft":false,"rockstar":false,"battlenet":false,"riot":false,"hoyoplay":false,"itch":false},
        "ui":{"onboardingCompleted":true,"steamCategoriesImported":true},
        "customGames":[{"id":"one","title":"Celeste","source":"custom","exe":"local-game.exe","shelf":"pc"},{"id":"two","title":"Papers, Please","source":"custom","exe":"other-local-game.exe","shelf":"pc"}]
    })).unwrap();
    cfg.emulators.auto_detect = false;
    cfg.launch.steam_prewarm = false;
    // Abort before starting any I/O tasks if discovery ever returns a machine-specific title.
    let verify = |games: &[Game]| {
        assert_eq!(games.len(), 2);
        assert!(games.iter().all(|g| matches!(
            (g.id.as_str(), g.title.as_str()),
            ("custom-one", "Celeste") | ("custom-two", "Papers, Please")
        )));
    };
    verify(&scanners::scan_all(&cfg).games);
    cfg.launch.intro_ms = 0;
    cfg.audio.sound_enabled = false;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    if offline {
        // This is a separate, single-test process. Redirect both GOG
        // directories to fixtures before any launch or discovery work.
        std::env::set_var("ProgramData", &dir);
        std::env::set_var("LOCALAPPDATA", &dir);
        rt.block_on(cached_store_achievements(&dir));
    }
    rt.block_on(async {
        for stage in ["cold", "warm"] {
            net::event(stage, "-", "-", "start");
            let t = Instant::now();
            let (mut app, task) = GameshelfApp::init(cfg.clone(), t, false, None);
            let elapsed = t.elapsed();
            println!(
                "{stage}: init {:?}, visible {} games",
                elapsed,
                app.games.len()
            );
            verify(&app.games);
            drain(&mut app, task).await;
            verify(&app.games);
            if stage == "cold" {
                let cache = serde_json::json!({"version":1,"games":app.games});
                std::fs::write(dir.join("gameshelf-cache.json"), cache.to_string()).unwrap();
                assert!(!storage::load_fast_cache().is_empty());
                continue;
            }
            app.intro_visible = false;
            net::event("search", "-", "-", "start");
            for msg in [
                Message::OpenSearch,
                Message::SearchChanged("Celeste".into()),
            ] {
                let task = app.update(msg);
                drain(&mut app, task).await;
            }
            verify(&app.games);
            let target = ui::search::matching_games(&app)[0].id.clone();
            assert_eq!(target, "custom-one");
            net::event("details", "-", "-", "start");
            let task = app.update(Message::SearchDetailsResult(target.clone()));
            drain(&mut app, task).await;
            assert_eq!(app.details_game().unwrap().id, target);
            let _ = app.handle_nav(NavButton::Back);
            net::event("rescan", "-", "-", "start");
            let task = app.update(Message::AutoScanTick);
            drain(&mut app, task).await;
            verify(&app.games);
            net::event("downloads", "-", "-", "start");
            let task = app.update(Message::OpenDownloads);
            drain(&mut app, task).await;
            let _ = app.handle_nav(NavButton::Back);
            if offline {
                for msg in [
                    Message::StartStoreWebAuth(StoreAuthProvider::Epic),
                    Message::CheckForUpdates,
                    Message::SyncGogLibrary,
                ] {
                    let task = app.update(msg);
                    drain(&mut app, task).await;
                }
                assert!(!std::fs::read_to_string(&file)
                    .unwrap()
                    .contains("\trequest"));
            } else {
                net::event("idle", "-", "-", "start");
                let begin = Instant::now();
                for second in 1..=300 {
                    tokio::time::sleep_until((begin + Duration::from_secs(second)).into()).await;
                    let task = app.update(Message::ClockTick);
                    drain(&mut app, task).await;
                    if second % 12 == 0 {
                        let task = app.update(Message::DownloadsPollTick);
                        drain(&mut app, task).await;
                    }
                }
                net::event("idle", "-", "-", "end");
            }
        }
    });
    println!("{}", std::fs::read_to_string(&file).unwrap());
}

/// Opt-in public assets only. Exercise a clean GameShelf profile without
/// reading loginusers, account stats, credentials or local configuration.
#[test]
#[ignore = "requires a local public schema and public asset requests"]
fn closed_launcher_assets() {
    assert!(std::env::args().any(|a| a == "--exact"));
    let root = PathBuf::from(std::env::var_os("GAMESHELF_TEST_STEAM").unwrap()).join("appcache");
    let temp = std::env::temp_dir().join(format!(
        "gs-m4-assets-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    std::fs::create_dir(&temp).unwrap();
    storage::set_audit_profile(temp.clone());
    net::start_audit(&temp.join("network.tsv"), false);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let appid = "1850570";
    let gid = format!("steam-{appid}");
    let file = format!("UserGameStatsSchema_{appid}.bin");
    let src = root.join("stats").join(&file);
    let stats = temp.join("fixture/appcache/stats");
    std::fs::create_dir_all(&stats).unwrap();
    let mut cfg = SteamConfig::default();
    cfg.path = temp.join("fixture").to_string_lossy().to_string();
    assert!(scanners::steam::local_stats_mtime(&cfg, appid).is_none());
    std::fs::copy(src, stats.join(file)).unwrap();
    assert!(scanners::steam::local_stats_mtime(&cfg, appid).is_some());
    let schema = scanners::steam::load_local_steam_achievements(&cfg, appid, Lang::En).unwrap();
    assert!(schema.items.len() > 48);
    net::with_offline(|| {
        rt.block_on(async {
            let local = scanners::steam::fetch_live_steam_achievements(&cfg, appid, Lang::En)
                .await
                .unwrap();
            assert_eq!(local.total, schema.total);
            let batch =
                achievement_icons::Batch::new(Some(root.join("achievementscache").join(appid)));
            let mut found = 0;
            for a in &schema.items {
                if batch
                    .load(&gid, &a.id, a.icon_url.as_deref().unwrap())
                    .await
                    .is_some()
                {
                    found += 1;
                }
            }
            println!("Offline Steam icon recovery {found}/{}", schema.total);
            assert_eq!(found, schema.total);
        })
    });
    rt.block_on(async {
        let mut app = test_app();
        let mut game = app.games[1].clone();
        game.id = gid.clone();
        game.appid = Some(appid.to_owned());
        app.config.steam = cfg;
        app.games = vec![game.clone()];
        app.details_game_id = Some(gid.clone());
        app.active_modal = ActiveModal::Details(DetailsTab::Achievements);
        // Use a clean cache and a Steam fixture containing only the public schema.
        std::fs::rename(temp.join("ach-cache"), temp.join("recovered")).unwrap();
        let job = app.load_achievements(game.clone(), false);
        drain(&mut app, job).await;
        println!(
            "Details icon handles {}/{}",
            app.ach_icons.len(),
            schema.total
        );
        assert!(app.loading_ach_icons.is_empty());
        assert_eq!(app.ach_icons.len(), schema.total);
        let synopsis = scanners::steam::fetch_store_synopsis("239030", Lang::It).await;
        let (info, _) = media::fetch_online_game_info("Celeste", Some("pc"), Lang::En).await;
        println!(
            "Public game descriptions Steam={} title lookup={}",
            synopsis.is_some(),
            info.overview.is_some()
        );
        game.appid = Some("239030".into());
        game.info.overview = None;
        scanners::restore_synopsis(&mut game, Lang::It);
        assert!(game.info.overview.is_some() && synopsis == game.info.overview);
        assert!(info.overview.is_some());
    });
}

async fn cached_store_achievements(dir: &Path) {
    let mut app = test_app();
    app.active_modal = ActiveModal::Details(DetailsTab::Achievements);
    let mut game = app.games[0].clone();
    game.installed = false;
    game.appid = Some("987654".into());
    let icon = image::DynamicImage::new_rgba8(8, 8);
    for (source, id, file, fixture) in [
        (
            GameSource::Epic,
            "epic-987654",
            "epic-connection/achievements_987654.json",
            r#"[{"id":"sample","displayName":"Example","lockedIconLink":"https://example.com/1.jpg","unlocked":false}]"#,
        ),
        (
            GameSource::Gog,
            "gog-987654",
            "GOG.com/Galaxy/storage/achievements_987654.json",
            r#"{"items":[{"achievement_id":"sample","name":"Example","image_url_locked":"https://example.com/1.jpg","unlocked":false}]}"#,
        ),
    ] {
        storage::atomic_write_bytes(&dir.join(file), fixture.as_bytes()).unwrap();
        let image_path = dir.join("ach-cache").join(id).join("sample.jpg");
        storage::atomic_write_bytes(&image_path, b"corrupt").unwrap();
        game.id = id.into();
        game.source = source;
        app.games = vec![game.clone()];
        app.details_game_id = Some(game.id.clone());
        let job = app.load_achievements(game.clone(), false);
        drain(&mut app, job).await;
        let summary = app.active_achievements.as_ref().unwrap();
        assert_eq!(summary.total, 1);
        let a = &summary.items[0];
        let key = achievement_icons::key(id, a);
        assert!(a.icon_url.is_some() && !app.ach_icons.contains_key(&key));
        assert!(app.loading_ach_icons.is_empty());
        icon.to_rgb8().save(&image_path).unwrap();
        let job = app.load_visible_icons();
        drain(&mut app, job).await;
        assert!(app.ach_icons.contains_key(&key));
        app.playing_game_id = Some(game.id.clone());
        app.active_modal = ActiveModal::NowPlaying;
        drop(ui::now_playing::view(&app));
        app.active_modal = ActiveModal::Details(DetailsTab::Achievements);
    }
    println!("Offline Epic and GOG fixtures restored both icons after a corrupt cache entry.");
}
