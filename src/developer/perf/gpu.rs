//! Windows counters are queried only while the developer Performance tab is
//! selected. Driver or access failures produce an unavailable metric.
use std::sync::{mpsc::{sync_channel,SyncSender},Arc,Mutex};
use windows_sys::Win32::System::Performance::*;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
type Readings=(Option<f64>,Option<u64>);
pub(super) struct Sampler{
    send: SyncSender<()>,
    latest: Arc<Mutex<Readings>>,
}
impl Sampler{
    pub fn start()->Option<Self>{
        let (send,recv)=sync_channel(1);
        let latest=Arc::new(Mutex::new((None,None)));
        let dest=latest.clone();
        std::thread::Builder::new().name("gameshelf-gpu-metrics".into()).spawn(move||{
            let Some(query)=Query::new() else{return};
            let engine=query.counter(r"\GPU Engine(*)\Utilization Percentage");
            let memory=query.counter(r"\GPU Process Memory(*)\Dedicated Usage");
            if engine.is_none() && memory.is_none(){return}
            while recv.recv().is_ok(){
                let pair=if unsafe{PdhCollectQueryData(query.0)}==0{
                    let busiest=engine.and_then(|c|values(c).into_iter().reduce(f64::max)).map(|n|n.min(100.));
                    let bytes=memory.and_then(|c|values(c).into_iter().reduce(|a,b|a+b)).map(|b|b as u64);
                    (busiest,bytes)
                }else{(None,None)};
                *dest.lock().unwrap_or_else(|e|e.into_inner())=pair;
            }
        }).ok()?;
        Some(Self{send,latest})
    }
    pub fn sample(&self)->Readings{
        let _=self.send.try_send(());
        std::mem::take(&mut *self.latest.lock().unwrap_or_else(|e|e.into_inner()))
    }
}

struct Query(isize);
impl Drop for Query{fn drop(&mut self){unsafe{PdhCloseQuery(self.0);}}}
impl Query{
    fn new()->Option<Self>{
        let mut handle=0;
        (unsafe{PdhOpenQueryW(std::ptr::null(),0,&mut handle)}==0).then(||Self(handle))
    }
    fn counter(&self,path:&str)->Option<isize>{
        let path:Vec<_>=path.encode_utf16().chain([0]).collect();
        let mut handle=0;
        (unsafe{PdhAddEnglishCounterW(self.0,path.as_ptr(),0,&mut handle)}==0).then_some(handle)
    }
}
fn values(counter:isize)->Vec<f64>{
    let (mut bytes,mut count)=(0,0);
    // PDH returns an array and its UTF-16 instance names in one buffer.
    // Allocate aligned, zero-filled storage and validate every returned range.
    unsafe{
        let fmt=PDH_FMT_DOUBLE|PDH_FMT_NOCAP100;
        if PdhGetFormattedCounterArrayW(counter,fmt,&mut bytes,&mut count,std::ptr::null_mut())!=PDH_MORE_DATA || bytes==0 || bytes>8*1024*1024{return vec![]}
        let mut data=vec![0u64;(bytes as usize).div_ceil(8)];
        let base=data.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let capacity=bytes as usize;
        if PdhGetFormattedCounterArrayW(counter,fmt,&mut bytes,&mut count,base)!=0 || bytes as usize>capacity || count as usize>capacity/std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>(){return vec![]}
        let prefix:Vec<_>=format!("pid_{}_",std::process::id()).encode_utf16().collect();
        std::slice::from_raw_parts(base,count as usize).iter().filter_map(|row|{
            let n=row.szName as usize;
            if n<base as usize || n>(base as usize+capacity).saturating_sub(prefix.len()*2) || !n.is_multiple_of(2){return None}
            if std::slice::from_raw_parts(row.szName,prefix.len())!=prefix || !matches!(row.FmtValue.CStatus,PDH_CSTATUS_VALID_DATA|PDH_CSTATUS_NEW_DATA){return None}
            let v=row.FmtValue.Anonymous.doubleValue;
            (v.is_finite()&&v>=0.).then_some(v)
        }).collect()
    }
}

#[test]
fn unavailable_or_per_process(){
    let Some(s)=Sampler::start() else{return};
    for _ in 0..3{
        let (load,mem)=s.sample();
        assert!(load.is_none_or(|v|(0.0..=100.0).contains(&v)));
        assert!(mem.is_none_or(|n|n<u64::MAX));
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}
