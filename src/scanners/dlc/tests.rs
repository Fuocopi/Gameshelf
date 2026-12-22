use super::*;
fn game(source:GameSource,installed:bool)->Game{
    let mut g=crate::test_app().games[0].clone();
    g.id=format!("{source:?}-12");g.appid=Some("12".into());g.source=source;
    g.info=GameInfo::default();g.installed=installed;g
}

#[test]
fn imported_ids_stay_provider_specific(){
    let raw=r#"{"games":[{"id":"12","title":"Base","dlc":[{"id":"32","title":"Bonus"}]},{"id":"27","type":"dlc","parentId":"12","title":"Music"}]}"#;
    let doc=json!({"rows":stores::parse_imported_owned_json(raw).unwrap(),"addons":imported_children(raw)});
    for source in [GameSource::Epic,GameSource::Gog,GameSource::Ea,GameSource::Ubisoft,GameSource::Xbox]{
        for installed in [true,false]{
            let mut games=vec![game(source,installed),game(GameSource::Steam,installed)];
            snapshot(&mut games,source,&doc);
            assert_eq!(games[0].info.catalog_dlc.len(),2);
            assert_eq!(games[0].info.owned_dlc,["27"]);
            assert!(games[0].info.installed_dlc.is_empty());
            assert!(games[1].info.catalog_dlc.is_empty());
        }
    }
}
#[test]
fn public_data_cannot_grant_entitlement_or_replace_install_status(){
    let raw=json!({"appid":12,"dlc":[{"id":42,"name":"Music","owned":true},{"id":42,"name":"Music"}]});
    let v=parse("12",&raw).unwrap();
    assert!(parse("123",&raw).is_none());
    assert!(parse("12",&json!({"appid":12})).is_none());
    for installed in [false,true]{
        let mut g=game(GameSource::Steam,installed);
        if installed{g.info.installed_dlc.push("42".into())}
        apply(&mut g,&v);apply(&mut g,&v);
        assert!(g.info.owned_dlc.is_empty());
        assert_eq!(g.info.installed_dlc.len(),usize::from(installed));
        assert_eq!(g.info.catalog_dlc,[("42".into(),"Music".into())]);
        let past=remember(&g.info,&[]);
        let mut fresh=GameInfo::default();restore(&mut fresh,&past);
        assert_eq!(fresh.past_dlc.len(),usize::from(installed));
        assert!(fresh.installed_dlc.is_empty());
    }
}
#[test]
fn local_dlc_requires_matching_game_and_safe_file(){
    let root=std::env::temp_dir().join(format!("gs-dlc-{}",std::process::id()));
    fs::create_dir(&root).unwrap();fs::write(root.join("bonus.bin"),b"1").unwrap();
    for source in [GameSource::Custom,GameSource::Emulator,GameSource::BattleNet,GameSource::Riot,GameSource::Minecraft,GameSource::Itch,GameSource::Rockstar,GameSource::HoyoPlay]{
        let mut g=game(source,true);g.install_dir=Some(root.display().to_string());
        let doc=json!([{"gameId":g.id,"dlc":[{"id":"x","file":"bonus.bin"},{"id":"y","file":"../bonus.bin"},{"id":"z","file":"missing"}]}]);
        local(std::slice::from_mut(&mut g),&doc);
        assert_eq!(g.info.installed_dlc,["x"]);
        g.installed=false;g.info=GameInfo::default();
        local(std::slice::from_mut(&mut g),&doc);
        assert!(g.info.installed_dlc.is_empty());assert_eq!(g.info.catalog_dlc.len(),3);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore="uses the selected local game index and official Steam public catalog"]
fn live_library(){
    assert!(std::env::args().any(|a|a=="--exact"));
    let profile=PathBuf::from(std::env::var_os("GAMESHELF_AUDIT_GAMES").unwrap());
    let path=std::env::temp_dir().join(format!("gameshelf-dlc-{}-{}",std::process::id(),chrono::Utc::now().timestamp_micros()));
    fs::create_dir(&path).unwrap();storage::set_audit_profile(path);
    let mut games:Vec<Game>=serde_json::from_value(read(&profile.join("gameshelf-cache.json")).unwrap()["games"].take()).unwrap();
    let cfg=crate::model::SteamConfig::default();
    let root=steam::resolve_steam_path(&cfg).unwrap();
    let catalog=steam::load_local_steam_appinfo(&root);
    let installed=steam::scan_installed_steam(&cfg);
    games.retain(|g|g.source!=GameSource::Steam || !g.installed);
    games.extend(installed);
    steam::link_addons(&mut games,&catalog);
    let group=|games:&[Game]|{
        for state in [true,false]{
            let items:Vec<_>=games.iter().filter(|g|g.source==GameSource::Steam&&g.installed==state).collect();
            println!("installed={state} bases={} linked={} DLC={} named={} confirmed_installed={}",items.len(),items.iter().filter(|g|!g.info.catalog_dlc.is_empty()).count(),items.iter().map(|g|g.info.catalog_dlc.len()).sum::<usize>(),items.iter().flat_map(|g|g.info.catalog_dlc.iter()).filter(|(_,name)|!name.is_empty()).count(),items.iter().map(|g|g.info.installed_dlc.len()).sum::<usize>());
        }
    };
    group(&games);
    let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let (mut count,mut failed,mut schemas,mut imgs,mut available)=(0,0,0,0,0);
    let mut recovered=0usize;
    let online_icons=std::env::var("GAMESHELF_PUBLIC_ICONS").as_deref()==Ok("yes");
    for game in games.iter_mut().filter(|g|g.source==GameSource::Steam){
        let Some(k)=game.appid.clone() else{continue};
        if let Some(summary)=steam::load_local_steam_achievements(&cfg,&k,Lang::En){
            let mut hash_index=None;
            let mut missing=Vec::new();
            schemas+=1;
            for a in &summary.items{
                imgs+=1;
                if let Some(url)=&a.icon_url{
                    if crate::achievement_icons::available_for_audit(&root,&profile,&k,&a.id,url,&mut hash_index){available+=1;}
                    else if online_icons && crate::achievement_icons::public_steam_icon(&game.id,url){missing.push((a.id.clone(),url.clone()));}
                }
            }
            if !missing.is_empty(){
                use iced::futures::{stream,StreamExt};
                let batch=crate::achievement_icons::Batch::new(None);
                let keys=rt.block_on(stream::iter(missing.iter().map(|(id,url)|batch.load(&game.id,id,url))).buffer_unordered(4).map(|img|usize::from(img.is_some())).collect::<Vec<_>>());
                recovered+=keys.iter().sum::<usize>();
                println!("icons processed={} local={} online_recovered={}",imgs,available,recovered);
            }
        }
        if std::env::var_os("GAMESHELF_PUBLIC_DLC").is_some(){
            if let Some(v)=rt.block_on(refresh(&k,Lang::En)){
                count+=1;assert!(cached(&k,Lang::En).is_some());apply(game,&v);
            }else{failed+=1}
            if failed>4 && count==0{break}
            std::thread::sleep(std::time::Duration::from_millis(350));
        }
    }
    println!("public responses={count} unavailable={failed} local achievement summaries={schemas} local icons={available}/{imgs} recovered={recovered}");group(&games);
    assert!(!games.is_empty());
}
