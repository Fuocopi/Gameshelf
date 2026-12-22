use std::{fs, path::Path};

pub(super) fn local_file(root: &Path, rel: &str) -> Option<String> {
    if !root.is_absolute() || !root.is_dir() {return None}
    let path=root.join(rel);
    if !path.is_file() || !path.canonicalize().ok()?.starts_with(root.canonicalize().ok()?){return None}
    Some(path.to_string_lossy().into_owned())
}

fn usable(name:&str)->bool{
    let name=name.to_ascii_lowercase();
    name.ends_with(".exe") && !["unins","uninstall","redist","crashreport","crashpad","crashhandler","crashsender","dxsetup","easyanticheat_setup","vcredist"].iter().any(|needle|name.contains(needle))
        && !matches!(name.as_str(),"setup.exe"|"install.exe"|"repair.exe"|"update.exe"|"updater.exe")
}

pub(super) fn verified_exe(root:&Path, exe:Option<&str>)->Option<String>{
    if !root.is_absolute() || !root.is_dir() {return None}
    if let Some(exe)=exe.filter(|s|!s.trim().is_empty()){
        let exe=exe.trim().trim_matches('"');
        if !usable(Path::new(exe).file_name()?.to_str()?) {return None}
        return local_file(root,exe)
    }
    find_primary_exe_in_dir(root)
}

pub(super) fn gog_exe(dir:Option<&str>, exe:Option<&str>)->Option<String>{
    let exe=exe?.trim().trim_matches('"');
    if exe.is_empty(){return None}
    let root=match dir.filter(|d| !d.trim().is_empty()){
        Some(dir)=>Path::new(dir.trim().trim_matches('"')),
        None=>Path::new(exe).parent()?
    };
    verified_exe(root,Some(exe))
}

pub(super) fn xbox_exe(root:&Path,xml:&str)->Option<String>{
    let doc=roxmltree::Document::parse(xml).ok()?;
    let mut declared=false;
    for node in doc.descendants().filter(|n|n.is_element()){
        let name=if node.has_tag_name("Executable"){node.attribute("Name")}else{node.attribute("Executable")};
        if let Some(rel)=name{
            declared=true;
            if !rel.trim().is_empty(){
                if let Some(path)=verified_exe(root,Some(rel)){return Some(path)}
            }
        }
    }
    if declared {None} else {verified_exe(root,None)}
}

// Limit heuristics to common game directories. Do not descend into dependencies
// or pick a maintenance executable simply because it is large.
pub(super) fn find_primary_exe_in_dir(root:&Path)->Option<String>{
    if !root.is_absolute(){return None}
    for child in ["","Bin","Bin/x64","Bin/Win64","Binaries/Win64","Binaries/Win32","Game/Bin","Game/Bin_LE","Win64","x64"]{
        let dir=root.join(child);
        let Ok(entries)=fs::read_dir(&dir) else{continue};
        let candidate=entries.flatten().filter_map(|e|{
            let name=e.file_name().to_str()?.to_owned();
            if !usable(&name) || !e.file_type().ok()?.is_file(){return None}
            let rel=Path::new(child).join(name);
            Some((e.metadata().ok()?.len(),local_file(root,rel.to_str()?)?))
        }).max();
        if let Some((_,path))=candidate{return Some(path)}
    }
    None
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn install_evidence_is_a_local_game_file(){
        let dir=std::env::temp_dir().join(format!("gameshelf-store-check-{}",std::process::id()));
        fs::create_dir(&dir).unwrap();
        let base=dir.join("Test");
        fs::create_dir_all(base.join("Game/Bin")).unwrap();
        fs::write(base.join("unins000.exe"),b"x").unwrap();
        fs::write(base.join("setup.exe"),b"x").unwrap();
        fs::write(dir.join("Outside.exe"),b"x").unwrap();
        assert!(verified_exe(&base,None).is_none());
        assert!(gog_exe(base.to_str(), Some("Game")).is_none());
        assert!(gog_exe(base.to_str(),Some("../Outside.exe")).is_none());
        let exe=base.join("Game/Bin/Play.exe");
        fs::write(&exe,b"x").unwrap();
        for found in [gog_exe(base.to_str(),Some("Game/Bin/Play.exe")),gog_exe(None,exe.to_str()),verified_exe(&base,None),
            xbox_exe(&base,r#"<Game><Identity Name="wrong.exe"/><ExecutableList><Executable Name="absent.exe"/><Executable Name="Game/Bin/Play.exe"/></ExecutableList></Game>"#)]{
            assert_eq!(Path::new(&found.unwrap()),exe);
        }
        assert!(xbox_exe(&base,"<Game><Executable Name='../Outside.exe'/></Game>").is_none());
        assert!(xbox_exe(&base,"<Game><Executable Name='stale.exe'/></Game>").is_none());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn epic_snapshot_isolates_bad_rows_and_addons(){
        let rows=super::super::epic_owned_rows(r#"{"rows":[{},{"id":"a","title":"A"},{"id":"a","title":"A"},{"id":"b","title":"B","mainGameItem":{"id":"a"}},{"id":"c","title":"C","isDLC":true},{"title":1},{"id":"d","title":"D"}]}"#,&Default::default());
        assert_eq!(rows.iter().map(|g|g.id.as_str()).collect::<Vec<_>>(),["epic-a","epic-d"]);
    }
}
