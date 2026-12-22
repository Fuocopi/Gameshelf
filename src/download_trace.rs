//! Opt-in, local, bounded timings. No arbitrary console text, paths,
// titles or account information cross this boundary.
use crate::model::{DownloadSnapshot as Row, SteamConfig};
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct Trace {
    start: Instant,
    file: std::fs::File,
    remaining: u32,
    next: u64,
    op: u64,
    jobs: std::collections::HashMap<String, u64>,
    shown: std::collections::HashMap<String, u64>,
}
static TRACE: OnceLock<Mutex<Trace>> = OnceLock::new();

pub fn start(cfg: &SteamConfig, flag: bool) {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_owned()))
    else {
        return;
    };
    if !flag && !dir.join("Gameshelf.trace-downloads").is_file() {
        return;
    }
    let Some(root) = crate::scanners::steam::resolve_steam_path(cfg) else {
        return;
    };
    let filename = format!(
        "downloads-{}-{}.tsv",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        std::process::id()
    );
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join(filename))
    else {
        return;
    };
    let _ = writeln!(
        file,
        "ms\top\tprovider\tapp\tstage\tseq\tsource\tphase\tbytes\ttotal\tage_s\trate_Bps"
    );
    let _ = TRACE.set(Mutex::new(Trace {
        start: Instant::now(),
        file,
        remaining: 10000,
        next: 0,
        op: 0,
        jobs: Default::default(),
        shown: Default::default(),
    }));
    event("start", "");
    // Observation only. Never activate, move or dismiss another window.
    let _ = std::thread::Builder::new()
        .name("download-timings".into())
        .spawn(move || crate::platform::windows::observe_focus(root, event, || true));
}

pub fn event(stage: &'static str, id: &str) {
    record(stage, id, None);
}
pub fn sample(row: &mut Row) {
    row.sample_seq = record("source", &row.appid, Some(row));
}
pub fn observe(stage: &'static str, row: &Row) {
    if row.sample_seq != 0 {
        record(stage, &row.appid, Some(row));
    }
}
fn record(stage: &'static str, id: &str, row: Option<&Row>) -> u64 {
    #[cfg(feature = "developer")]
    let live = crate::developer::events::steam(stage, id, row);
    #[cfg(not(feature = "developer"))]
    let live = 0;
    let Some(mut log) = TRACE.get().and_then(|m| m.lock().ok()) else {
        return live;
    };
    if log.remaining == 0 || !id.is_empty() && !crate::downloads::valid_id(id) {
        return live;
    }
    let mut seq = row.map_or(0, |r| r.sample_seq);
    if stage == "view" && log.shown.insert(id.to_owned(), seq) == Some(seq) {
        return seq;
    }
    if stage == "source" {
        log.next += 1;
        seq = if live != 0 { live } else { log.next };
    }
    let ms = log.start.elapsed().as_millis();
    if stage == "click" || (!id.is_empty() && !log.jobs.contains_key(id)) {
        log.op += 1;
        let op = log.op;
        log.jobs.insert(id.to_owned(), op);
    }
    let op = log.jobs.get(id).copied().unwrap_or(log.op);
    let (source, phase, n, d, age, speed) = row.map_or(("-", "-", 0, 0, 0, 0), |r| {
        let phase = if r.phase.len() <= 24 && r.phase.bytes().all(|c| c.is_ascii_alphabetic()) {
            r.phase.as_str()
        } else {
            "unknown"
        };
        (
            if r.live_at.is_some() {
                "console"
            } else {
                "manifest"
            },
            phase,
            r.bytes_downloaded,
            r.bytes_to_download,
            r.age_secs.unwrap_or_default(),
            r.speed_bps.unwrap_or_default(),
        )
    });
    log.remaining -= 1;
    let _ = writeln!(
        log.file,
        "{ms}\t{op}\tSteam\t{id}\t{stage}\t{seq}\t{source}\t{phase}\t{n}\t{d}\t{age}\t{speed}"
    );
    seq
}

#[cfg(feature = "developer")]
pub(crate) fn tracing() -> bool {
    TRACE.get().is_some()
}
