//! Provider and parent IDs are the join keys. Display names never grant
//! ownership, and an owned license alone says nothing about local files.
use super::{steam,stores};
use crate::{model::{AppConfig,Game,GameInfo,GameSource,Lang},storage,net};
use serde_json::{json,Value};
use std::{collections::{HashMap,HashSet},fs,path::{Path,PathBuf}};

type List=Vec<(String,String)>;
fn id(v:&Value)->Option<String>{
    let s=match v {Value::String(s)=>s.trim().to_owned(),Value::Number(n)=>n.as_u64()?.to_string(),_=>return None};
    (!s.is_empty() && s.len()<=256 && !s.chars().any(char::is_control)).then_some(s)
}
fn field(v:&Value,keys:&[&str])->Option<String>{keys.iter().find_map(|k|id(&v[*k]))}
fn product(v:&Value)->Option<String>{field(v,&["id","appId","appid","productId","titleId","catalogItemId","gameId"]).or_else(||id(v))}
fn parent(v:&Value)->Option<String>{
    field(v,&["parentId","parentGameId","parentAppId","parentAppid","baseGameId","mainGameAppName","rootGameId","parent"])
        .or_else(||product(&v["mainGameItem"])).or_else(||product(&v["parent"]))
}
fn rows(v:&Value)->&[Value]{
    v.as_array().or_else(||["rows","games","items","products"].iter().find_map(|k|v[*k].as_array())).map(Vec::as_slice).unwrap_or_default()
}
fn name(v:&Value)->String{field(v,&["title","name","displayName"]).unwrap_or_default()}
fn own(v:&Value,default:bool)->bool{["owned","isOwned","inLibrary"].iter().find_map(|k|v[*k].as_bool()).unwrap_or(default)}
fn read(path:&Path)->Option<Value>{
    let meta=path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len()>16*1024*1024{return None}
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub(super) fn children(item:&Value,owned:bool)->Vec<Value>{
    let mut out=Vec::new();
    for field in ["dlc","dlcs","addons","addOns","dlcItemList","ownedDlc","expanded_dlcs"]{
        for v in rows(&item[field]).iter().take(8192){
            if let Some(id)=product(v){
                out.push(json!({"id":id,"title":name(v),"owned":own(v,field=="ownedDlc" || (owned && field=="dlcs"))}));
            }
        }
    }
    out
}
pub(super) fn imported_children(raw:&str)->Vec<Value>{
    let Ok(data)=serde_json::from_str::<Value>(raw) else{return Vec::new()};
    rows(&data).iter().filter(|v|stores::is_addon_record(v)).filter_map(|v|{
        Some(json!({"parentId":parent(v)?,"id":product(v)?,"title":name(v),"owned":own(v,true)}))
    }).collect()
}

pub(super) fn add(info:&mut GameInfo,key:&str,title:&str,owned:bool,installed:bool){
    if let Some((_,current))=info.catalog_dlc.iter_mut().find(|(k,_)|k==key){
        if current.is_empty() && !title.is_empty(){*current=title.to_owned()}
    }else{info.catalog_dlc.push((key.into(),title.into()))}
    if owned && !info.owned_dlc.iter().any(|k|k==key){info.owned_dlc.push(key.into())}
    if installed && !info.installed_dlc.iter().any(|k|k==key){info.installed_dlc.push(key.into())}
}

pub(crate) fn remember(info:&GameInfo,old:&[(String,String)])->List{
    let mut map:HashMap<_,_>=old.iter().cloned().collect();
    for k in &info.installed_dlc{
        let title=info.catalog_dlc.iter().find(|(id,_)|id==k).map(|p|p.1.clone()).unwrap_or_default();
        if !title.is_empty() || !map.contains_key(k){map.insert(k.clone(),title);}
    }
    let mut out:List=map.into_iter().collect();out.sort();out
}
pub(crate) fn restore(info:&mut GameInfo,past:&[(String,String)]){
    for (key,title) in past{
        add(info,key,title,false,false);
        if !info.installed_dlc.contains(key){info.past_dlc.push(key.clone())}
    }
}

pub(super) fn installed_files(games:&mut [Game]){
    for g in games.iter_mut().filter(|g|g.source==GameSource::Gog && g.installed){
        let Some((dir,base))=g.install_dir.as_ref().zip(g.appid.as_ref()) else{continue};
        let Ok(entries)=fs::read_dir(dir) else{continue};
        for entry in entries.flatten(){
            let file=entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !file.starts_with("goggame-") || !file.ends_with(".info"){continue}
            let Some(v)=read(&entry.path()) else{continue};
            let Some(child)=field(&v,&["gameId"]) else{continue};
            if &child!=base && file==format!("goggame-{child}.info") && field(&v,&["rootGameId"]).as_ref()==Some(base) {
                add(&mut g.info,&child,&name(&v),false,true);
            }
        }
    }
}

fn snapshot(games:&mut Vec<Game>,source:GameSource,doc:&Value){
    let mut map:HashMap<String,Vec<Value>>=HashMap::new();
    let mut hidden=HashSet::new();
    let mut entitlements=HashSet::new();
    for row in rows(doc).iter().chain(rows(&doc["addons"])){
        let Some(k)=product(row) else{continue};
        if own(row,true){entitlements.insert(k.clone());}
        if stores::is_addon_record(row) || parent(row).is_some(){
            if let Some(base)=parent(row).filter(|base|base!=&k){
                map.entry(base).or_default().push(json!({"id":k,"title":name(row),"owned":own(row,true)}));
                hidden.insert(k.clone());
                if let Some(artifact)=id(&row["artifact"]){hidden.insert(artifact);}
            }
        }else{
            for c in children(row,false){
                if let Some(child)=product(&c).filter(|s|s!=&k){
                    hidden.insert(child);
                    map.entry(k.clone()).or_default().push(c);
                }
            }
        }
    }
    games.retain_mut(|g|{
        if g.source!=source || g.id.starts_with("manual-owned-"){return true}
        let Some(key)=g.appid.as_deref() else{return true};
        if hidden.contains(key) && !map.contains_key(key){return false}
        let mut current=map.get(key).into_iter().flatten();
        for row in &mut current{
            if let Some(k)=product(row).filter(|k|k!=key){
                add(&mut g.info,&k,&name(row),own(row,false),false);
            }
        }
        // Only a DLC explicitly present in an account library can be marked owned.
        for (k,_) in &g.info.catalog_dlc{
            if entitlements.contains(k) && !g.info.owned_dlc.contains(k){g.info.owned_dlc.push(k.clone());}
        }
        true
    });
}

// A local manifest can also supply explicit relationships for manual games,
// emulator profiles and providers without a queryable add-on index.
fn local(games:&mut [Game],doc:&Value){
    for entry in rows(doc){
        let Some(base)=field(entry,&["gameId"]) else{continue};
        let Some(g)=games.iter_mut().find(|g|g.id==base) else{continue};
        for row in rows(&entry["dlc"]){
            let Some(k)=product(row) else{continue};
            let installed=g.installed && row["file"].as_str().is_some_and(|rel|{
                let Some(dir)=g.install_dir.as_deref() else{return false};
                let Ok(root)=Path::new(dir).canonicalize() else{return false};
                let path=Path::new(rel);
                !path.is_absolute() && path.components().all(|c|matches!(c,std::path::Component::Normal(_)))
                    && root.join(path).canonicalize().is_ok_and(|p|p.starts_with(&root)&&p.is_file())
            });
            add(&mut g.info,&k,&name(row),own(row,false),installed);
        }
    }
}

pub(super) fn resolve(games:&mut Vec<Game>,cfg:&AppConfig){
    use GameSource::*;
    let root=storage::data_dir();
    let st=&cfg.stores;
    for (source,enabled,path) in [(Epic,st.epic,"epic-connection/owned.json"),(Gog,st.gog,"gog-owned.json"),(Xbox,st.xbox,"xbox-owned.json"),(Ea,st.ea,"ea-owned.json"),(Ubisoft,st.ubisoft,"ubisoft-owned.json")]{
        if enabled{
            if let Some(v)=read(&root.join(path)){snapshot(games,source,&v);}
        }
    }
    if cfg.steam.enabled{
        for g in games.iter_mut().filter(|g|g.source==Steam){
            if let Some(k)=g.appid.as_deref(){
                if let Some(v)=cached(k,cfg.language){merge(&mut g.info,&v)}
            }
        }
        let account=steam::resolve_steam_path(&cfg.steam).as_deref().and_then(steam::active_steam_user_id).and_then(|v|v.parse::<u32>().ok()).map(|n|76561197960265728+n as u64);
        if let Some(account)=account{
            if let Some(doc)=read(&root.join(format!("owned-{account}.json"))){snapshot(games,Steam,&doc);}
        }
    }
    if let Some(doc)=read(&root.join("dlc.json")){local(games,&doc)}
    for g in games{
        if !g.installed {g.info.installed_dlc.clear()}
        g.info.catalog_dlc.sort_by_cached_key(|(id,name)|(name.is_empty(),name.to_lowercase(),id.clone()));
    }
}

#[derive(Clone,Debug,serde::Serialize,serde::Deserialize)]
pub(crate) struct Catalog{appid:String,when:i64,titles:List}
fn file(appid:&str,lang:Lang)->Option<PathBuf>{
    if !crate::downloads::valid_id(appid){return None}
    Some(storage::data_dir().join("dlc-cache").join(format!("{appid}-{lang:?}.json")))
}
fn cached(appid:&str,lang:Lang)->Option<Catalog>{
    let data:Catalog=serde_json::from_value(read(&file(appid,lang)?)?).ok()?;
    (data.appid==appid && data.titles.iter().all(|(id,_)|crate::downloads::valid_id(id)&&id!=appid)).then_some(data)
}
fn parse(appid:&str,v:&Value)->Option<Catalog>{
    if product(&v["appid"])?.as_str()!=appid{return None}
    let mut titles=List::new();
    let mut seen=HashSet::new();
    for row in v.get("dlc")?.as_array()?.iter().take(8192){
        let key=product(row)?;
        if !crate::downloads::valid_id(&key) || key==appid{return None}
        let title=name(row);
        if seen.insert(key.clone()){titles.push((key,title));}
    }
    Some(Catalog{appid:appid.into(),when:chrono::Utc::now().timestamp(),titles})
}
pub(crate) fn merge(info:&mut GameInfo,data:&Catalog){
    if info.dlc_checked.is_some_and(|t|t>data.when){return}
    info.dlc_checked=Some(data.when);
    for (key,title) in &data.titles{
        add(info,key,title,false,false);
        if !title.is_empty(){
            if let Some((_,v))=info.catalog_dlc.iter_mut().find(|(k,_)|k==key){v.clone_from(title)}
        }
    }
}
pub(crate) async fn refresh(appid:&str,lang:Lang)->Option<Catalog>{
    if net::offline() || !crate::downloads::valid_id(appid){return None}
    let path=file(appid,lang)?;
    if let Some(cache)=cached(appid,lang).filter(|v|(0..86400).contains(&(chrono::Utc::now().timestamp()-v.when))){return Some(cache)}
    let locale=if lang==Lang::It{"italian"}else{"english"};
    let client=net::Client::builder("steam-library").timeout(std::time::Duration::from_secs(8)).build().ok()?;
    let reply=client.get(format!("https://store.steampowered.com/api/dlcforapp/?appid={appid}&l={locale}")).send().await.ok()?;
    if !reply.status().is_success(){return None}
    let doc=reply.json::<Value>().await.ok()?;
    let data=parse(appid,&doc)?;
    let _=storage::atomic_write_bytes(&path,&serde_json::to_vec(&data).ok()?);
    Some(data)
}

pub(crate) fn detail_task(game:&Game,lang:Lang)->iced::Task<crate::state::Message>{
    let Some(app)=game.appid.clone().filter(|s|crate::downloads::valid_id(s)) else{return iced::Task::none()};
    if game.source!=GameSource::Steam || net::offline() {return iced::Task::none()}
    let id=game.id.clone();
    iced::Task::perform(async move{refresh(&app,lang).await},move |result|crate::state::Message::DlcLoaded(id.clone(),lang,result))
}
pub(crate) fn apply(game:&mut Game,data:&Catalog){
    if game.source==GameSource::Steam && game.appid.as_deref()==Some(&data.appid){merge(&mut game.info,data)}
}

#[cfg(test)]
mod tests;

// Only an explicit library action visits every Steam product. A normal
// background scan reads local data only. Reuse earlier successes on failure.
pub(crate) async fn refresh_all(ids:Vec<String>,lang:Lang)->(usize,usize){
    let mut ok=0;
    let total=ids.len();
    let mut failures=0;
    for id in ids{
        if failures>=5 || net::offline(){break}
        if cached(&id,lang).is_some_and(|v|(0..86400).contains(&(chrono::Utc::now().timestamp()-v.when))){ok+=1;continue}
        if refresh(&id,lang).await.is_some(){ok+=1;failures=0;}else{failures+=1;}
        tokio::time::sleep(std::time::Duration::from_millis(450)).await;
    }
    (ok,total)
}
