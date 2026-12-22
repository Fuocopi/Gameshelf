use super::*;
use crate::model::KnownOwnedGame;
use std::io::Read;

fn ext(path:&Path)->String{path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()}
fn descriptor(path:&Path)->bool{matches!(ext(path).as_str(),"cue"|"m3u"|"m3u8")}

fn references(path:&Path)->Option<Vec<PathBuf>>{
    let mut raw=String::new();
    fs::File::open(path).ok()?.take(262145).read_to_string(&mut raw).ok()?;
    if raw.len()>262144{return None}
    let mut parts=Vec::new();
    let cue=ext(path)=="cue";
    for row in raw.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|r|!r.is_empty()&&!r.starts_with('#')){
        let name=if cue{
            if !row.split_whitespace().next()?.eq_ignore_ascii_case("file"){continue}
            let tail=row.get(4..)?.trim();
            if let Some(quoted)=tail.strip_prefix('"'){quoted.split_once('"')?.0}
            else{tail.split_whitespace().next()?}
        }else{row.trim_matches('"')};
        let rel=Path::new(name);
        if name.is_empty() || rel.is_absolute() || name.contains(':') || rel.components().any(|c|matches!(c,std::path::Component::ParentDir)) {return None}
        let part=path.parent()?.join(rel);
        if !cue && matches!(ext(&part).as_str(),"m3u"|"m3u8") || cue && descriptor(&part){return None}
        parts.push(part);
        if parts.len()>1024{return None}
    }
    (!parts.is_empty()).then_some(parts)
}

// A broken descriptor cannot suppress a playable disc. Resolve cue sheets
// before playlists so an incomplete multi-disc set keeps its good discs.
pub(super) fn group(roms:&mut Vec<PathBuf>){
    let mut hidden=HashSet::new();
    let mut bad=HashSet::new();
    let key=|p:&Path|p.to_string_lossy().to_ascii_lowercase();
    let candidates:HashSet<_>=roms.iter().map(|p|key(p)).collect();
    for cue in [true,false]{
        for rom in roms.iter().filter(|r|descriptor(r)&&(ext(r)=="cue")==cue){
            if let Some(parts)=references(rom).filter(|ps|ps.iter().all(|p|{
                if !cue && (!candidates.contains(&key(p)) || bad.contains(&key(p))) {return false}
                if cue && !matches!(ext(p).as_str(),"bin"|"iso"|"img"|"wav"|"mp3"|"flac"|"ogg"|"aif"|"aiff"|"ape"|"raw"){return false}
                if !p.is_file(){return false}
                let Ok(root)=rom.parent().unwrap().canonicalize() else{return false};
                p.canonicalize().is_ok_and(|f| f.starts_with(root))
            })){
                hidden.extend(parts.iter().map(|p|key(p)));
            }else{bad.insert(key(rom));}
        }
    }
    roms.retain(|p|!bad.contains(&key(p))&&!hidden.contains(&key(p)));
}

// Only the quoted path that the scanner inserted under the recorded ROM
// folder identifies a disc. Additional flags and cores are profile identity.
fn rom<'a>(args:&'a str,dir:&str)->Option<&'a str>{
    let mut paths=args.split('"').skip(1).step_by(2).filter(|p|Path::new(p).parent()==Some(Path::new(dir)));
    let item=paths.next()?;
    paths.next().is_none().then_some(item)
}
pub(crate) fn missing_rom(game:&Game)->bool{
    let Some((args,dir))=game.launch_args.as_deref().zip(game.install_dir.as_deref()) else{return false};
    rom(args,dir).is_some_and(|path|!Path::new(path).is_file())
}
fn fingerprint(console:&str,exe:&str,args:&str,dir:&str,size:u64)->Option<(String,u64)>{
    let path=rom(args,dir)?;
    let name=Path::new(path).file_name()?.to_str()?;
    if size==0 || descriptor(Path::new(path)){return None}
    Some((profile_key(console,exe,&args.replace(path,name)),size))
}

pub(super) fn relink(games:&mut [Game],saved:&HashMap<String,KnownOwnedGame>){
    let mut old:HashMap<_,Vec<&KnownOwnedGame>>=HashMap::new();
    for entry in saved.values().filter(|e|e.source==GameSource::Emulator){
        let (Some(console),Some(exe),Some(args),Some(dir),Some(size))=(&entry.console_id,&entry.exe_path,&entry.launch_args,&entry.install_dir,entry.rom_bytes) else{continue};
        if let Some(key)=fingerprint(console,exe,args,dir,size){
            old.entry(key).or_default().push(entry);
        }
    }
    if old.is_empty(){return}
    let mut fresh:HashMap<_,Vec<usize>>=HashMap::new();
    for (i,g) in games.iter().enumerate(){
        let (Some(exe),Some(args),Some(dir))=(&g.exe_path,&g.launch_args,&g.install_dir)else{continue};
        if let Some(key)=fingerprint(&g.shelf_id,exe,args,dir,g.size_bytes){
            fresh.entry(key).or_default().push(i);
        }
    }
    for (key,indices) in fresh{
        let [i]=indices.as_slice() else{continue};
        let Some([prior])=old.get(&key).map(Vec::as_slice) else{continue};
        if saved.contains_key(&games[*i].id){continue}
        let Some(path)=rom(prior.launch_args.as_deref().unwrap(),prior.install_dir.as_deref().unwrap()) else{continue};
        if !matches!(Path::new(path).try_exists(),Ok(false)){continue}
        let g=&mut games[*i];
        g.id=prior.id.clone();
        g.cover_path=prior.cover_path.clone().or_else(||find_cached_emulator_cover(&g.id)).or_else(||g.cover_path.take());
        g.hero_path=prior.hero_path.clone();
    }
}

#[test]
fn discs_and_unrelated_tracks(){
    let root=std::env::temp_dir().join(format!("gs-disc-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    for (name,data) in [("A Disk.bin","x"),("B.bin","x"),("Extra.bin","x"),("A.cue","FILE \"A Disk.bin\" BINARY"),("B.cue","file B.bin BINARY"),("Both.m3u","\u{feff}#EXTM3U\nA.cue\nB.cue"),("Bad.cue","FILE ../Extra.bin BINARY"),("broken.m3u","Extra.bin\nabsent.bin")]{
        fs::write(root.join(name),data).unwrap();
    }
    let scan=||scan_roms_across_dirs(&[root.to_string_lossy().into()],&["cue".into(),"m3u".into(),"bin".into()],"ps1");
    assert_eq!(scan(),[root.join("Both.m3u"),root.join("Extra.bin")]);
    fs::remove_file(root.join("B.bin")).unwrap();
    assert_eq!(scan(),[root.join("A.cue"),root.join("Extra.bin")]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_unambiguous_moves_reuse_history(){
    let root=std::env::temp_dir().join(format!("gs-move-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    let make=|folder:&str|{
        let p=root.join(folder).join("A.gba");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p,b"game").unwrap();
        build_game_from_rom(&p,&root.join("Emu.exe"),"gba","-f {rom}")
    };
    let a=make("a");
    assert!(!missing_rom(&a));
    let entry:KnownOwnedGame=serde_json::from_value(serde_json::json!({"id":"previous","title":"A","source":a.source,"consoleId":"gba","exePath":a.exe_path,"installDir":a.install_dir,"launchArgs":a.launch_args,"romBytes":4})).unwrap();
    let saved=HashMap::from([(entry.id.clone(),entry)]);
    fs::remove_file(root.join("a/A.gba")).unwrap();
    assert!(missing_rom(&a));
    let mut games=[make("b"),make("c")];
    relink(&mut games,&saved);
    assert!(games.iter().all(|g|g.id!="previous"));
    relink(&mut games[..1],&saved);
    assert_eq!(games[0].id,"previous");
    fs::remove_dir_all(root).unwrap();
}
