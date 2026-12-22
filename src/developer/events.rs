//! Only canonical Steam app numbers, static categories and measured numbers enter the ring.
use super::trace::{Capture, End, Mode};
use crate::model::DownloadSnapshot;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, OnceLock,
    },
    time::Instant,
};

const MAX_ROWS: usize = 768;
const MAX_BYTES: usize = 192 * 1024;
static SESSION: AtomicU64 = AtomicU64::new(0);
static NEXT: AtomicU64 = AtomicU64::new(1);
static LOG: OnceLock<Mutex<Option<Log>>> = OnceLock::new();
fn next() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub key: u64,
    pub op: u64,
    pub job: Option<u32>,
    pub ms: u64,
    pub group: &'static str,
    pub level: &'static str,
    pub text: String,
}
impl Entry {
    pub fn line(&self) -> String {
        format!(
            "{} ms\t{}\t{}\t#{}\t{}\t{}",
            self.ms,
            self.level,
            self.group,
            self.op,
            self.job.map(|n| n.to_string()).unwrap_or_default(),
            self.text
        )
    }
    fn cost(&self) -> usize {
        std::mem::size_of::<Self>() + self.text.capacity()
    }
}
#[derive(Default)]
struct Job {
    op: u64,
    shown: u64,
    started: u64,
    source: u64,
    receipt: Option<u64>,
    seq: u64,
}
struct Log {
    start: Instant,
    bytes: usize,
    rows: VecDeque<Entry>,
    jobs: HashMap<u32, Job>,
    focus_op: u64,
    watch: Option<Capture>,
}
impl Log {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            bytes: 0,
            rows: VecDeque::new(),
            jobs: HashMap::new(),
            focus_op: 0,
            watch: None,
        }
    }
    fn ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    fn push(
        &mut self,
        op: u64,
        job: Option<u32>,
        group: &'static str,
        level: &'static str,
        text: String,
    ) {
        let e = Entry {
            key: next(),
            op,
            job,
            group,
            level,
            text,
            ms: self.ms(),
        };
        if e.cost() > MAX_BYTES {
            return;
        }
        self.bytes += e.cost();
        self.rows.push_back(e);
        while self.bytes > MAX_BYTES || self.rows.len() > MAX_ROWS {
            if let Some(old) = self.rows.pop_front() {
                self.bytes -= old.cost();
            }
        }
    }
    fn steam(&mut self, stage: &str, id: &str, row: Option<&DownloadSnapshot>) -> u64 {
        let now = self.ms();
        let focus = matches!(
            stage,
            "gameshelf-front"
                | "other-front"
                | "steam-front"
                | "steam-dialog"
                | "steam-hidden"
                | "steam-visible"
        );
        if focus {
            if let Some(trace) = self.watch.as_mut() {
                trace.focus(stage, now);
            }
            let job = self
                .jobs
                .iter()
                .find(|(_, j)| j.op == self.focus_op)
                .map(|(id, _)| *id)
                .filter(|id| *id != 0);
            self.push(
                self.focus_op,
                job,
                "Steam",
                "INFO",
                format!("focus  {stage}"),
            );
            return 0;
        }
        if !matches!(
            stage,
            "click"
                | "startup"
                | "install"
                | "uninstall"
                | "queue"
                | "probe"
                | "sent"
                | "dispatch-failed"
                | "source"
                | "receive"
                | "view"
        ) {
            return 0;
        }
        let id = if crate::downloads::valid_id(id) {
            id.parse::<u32>().ok()
        } else if id.is_empty() {
            Some(0)
        } else {
            None
        };
        let Some(id) = id else { return 0 };
        if self.jobs.len() >= 64 && !self.jobs.contains_key(&id) {
            if let Some(old) = self
                .jobs
                .iter()
                .min_by_key(|(_, j)| j.started)
                .map(|(i, _)| *i)
            {
                self.jobs.remove(&old);
            }
        }
        let job = self.jobs.entry(id).or_default();
        if job.op == 0 || matches!(stage, "click" | "queue" | "uninstall") {
            *job = Job {
                op: next(),
                started: now,
                ..Default::default()
            };
        }
        if matches!(stage, "click" | "install" | "uninstall" | "queue") {
            self.focus_op = job.op;
        }
        let op = job.op;
        let mut seq = 0;
        let mut level = "INFO";
        let text = if let Some(row) = row {
            if row.provider != crate::provider_core::ProviderId::Steam {
                return 0;
            }
            seq = row.sample_seq;
            if stage == "view" && job.shown == seq {
                return seq;
            }
            // The console keeps only the current poll's clock. A later UI
            // message may still match an older point in the bounded trace.
            if matches!(stage, "receive" | "view") && seq != job.seq {
                if let Some(trace) = self.watch.as_mut() {
                    trace.event(now, id, op, stage, seq, Some(row));
                }
                return 0;
            }
            let delta = match stage {
                "source" => {
                    seq = next();
                    job.receipt = None;
                    job.seq = seq;
                    let gap = now.saturating_sub(job.source.max(job.started));
                    job.source = now;
                    format!("sample_gap={gap}ms")
                }
                "receive" => {
                    if seq == 0 {
                        return 0;
                    }
                    job.receipt = Some(now);
                    format!("worker={}ms", now.saturating_sub(job.source))
                }
                "view" => {
                    if seq == 0 {
                        return 0;
                    }
                    let Some(received) = job.receipt else {
                        return 0;
                    };
                    job.shown = seq;
                    format!("view={}ms", now.saturating_sub(received))
                }
                _ => return 0,
            };
            let phase = match row.phase.as_str() {
                s @ ("Downloading" | "Preparing" | "Awaiting" | "Paused" | "Started" | "Queued"
                | "Failed" | "Committing" | "Preallocating" | "Staging" | "Verifying"
                | "Missing" | "Finishing") => s,
                _ => "unknown",
            };
            let age = row.age_secs.unwrap_or_default().max(row.stale_secs);
            if age >= 3 || matches!(phase, "Failed" | "Missing") {
                level = "WARN"
            }
            format!(
                "{stage}  seq={seq}  {}  {phase}  {}/{} B  age={age}s  {delta}",
                if row.live_at.is_some() {
                    "console"
                } else {
                    "manifest"
                },
                row.bytes_downloaded,
                row.bytes_to_download
            )
        } else {
            if stage == "dispatch-failed" {
                level = "ERROR"
            }
            format!(
                "{stage}  elapsed={}ms  {}",
                now.saturating_sub(job.started),
                match stage {
                    "dispatch-failed" => "dispatch error",
                    "sent" => "accepted",
                    _ => "observed",
                }
            )
        };
        if let Some(trace) = self.watch.as_mut() {
            trace.event(now, id, op, stage, seq, row);
        }
        self.push(op, (id != 0).then_some(id), "Steam", level, text);
        seq
    }
}
pub(super) fn begin() -> u64 {
    let id = next();
    *LOG.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(Log::new());
    SESSION.store(id, Ordering::Release);
    id
}
pub(super) fn end(session: u64) {
    if SESSION
        .compare_exchange(session, 0, Ordering::AcqRel, Ordering::Relaxed)
        .is_ok()
    {
        if let Some(mut log) = LOG.get().and_then(|m| m.lock().ok()) {
            *log = None;
        }
    }
}
fn record<R: Default>(session: u64, f: impl FnOnce(&mut Log) -> R) -> R {
    if session == 0 {
        return R::default();
    }
    if let Some(mut log) = LOG.get().and_then(|m| m.lock().ok()) {
        if session == SESSION.load(Ordering::Acquire) {
            if let Some(log) = log.as_mut() {
                return f(log);
            }
        }
    }
    R::default()
}
pub(super) fn watch(session: u64, mode: Mode, id: u32, observer: bool) -> bool {
    record(session, |log| {
        if id == 0 || mode == Mode::Replay || log.watch.as_ref().is_some_and(|c| c.end.is_none()) {
            return false;
        }
        log.watch = Some(Capture::new(mode, id, observer, log.ms()));
        true
    })
}
pub(super) fn capture(session: u64, finish: bool) -> Option<Capture> {
    record(session, |log| {
        let now = log.ms();
        let trace = log.watch.as_mut()?;
        if finish {
            trace.stop(now, End::User)
        } else {
            trace.advance(now)
        }
        Some(trace.clone())
    })
}

pub(super) fn snapshot(session: u64) -> Vec<Entry> {
    record(session, |log| log.rows.iter().rev().cloned().collect())
}
pub(crate) fn steam(stage: &str, id: &str, row: Option<&DownloadSnapshot>) -> u64 {
    record(SESSION.load(Ordering::Acquire), |log| {
        log.steam(stage, id, row)
    })
}
pub(super) fn result(session: u64, case: &'static str, ok: bool, ms: u64, detail: &str) -> u64 {
    let op = next();
    record(session, |log| {
        log.push(
            op,
            None,
            "Test",
            "INFO",
            format!("{case}  replay  isolated"),
        );
        log.push(
            op,
            None,
            "Test",
            if ok { "PASS" } else { "FAIL" },
            format!("{case}  {ms}ms  {detail}"),
        );
    });
    op
}

// A ticket retains only approved categorical values. Request URLs, paths, body data,
// arbitrary host names and raw errors never enter the diagnostics layer.
pub(crate) struct Ticket {
    session: u64,
    start: Instant,
    host: &'static str,
    purpose: &'static str,
    method: &'static str,
    pub status: u16,
    pub bytes: u64,
    pub complete: bool,
    pub interrupted: bool,
}
impl Ticket {
    pub fn start(host: &str, purpose: &str, method: &str) -> Option<Self> {
        let session = SESSION.load(Ordering::Acquire);
        if session == 0 {
            return None;
        }
        let host = crate::net::known_host(host);
        let purpose = [
            "github",
            "steam-library",
            "store-sync",
            "overlay-image",
            "art-and-catalog",
            "achievements",
        ]
        .into_iter()
        .find(|p| *p == purpose)
        .unwrap_or("other");
        let method = ["GET", "PATCH", "POST"]
            .into_iter()
            .find(|p| *p == method)
            .unwrap_or("other");
        Some(Self {
            session,
            start: Instant::now(),
            host,
            purpose,
            method,
            status: 0,
            bytes: 0,
            complete: false,
            interrupted: false,
        })
    }
}
impl Drop for Ticket {
    fn drop(&mut self) {
        record(self.session, |l| {
            let state = if self.status == 0 {
                "transport-error"
            } else if self.interrupted {
                "interrupted"
            } else if self.status >= 400 {
                "http-error"
            } else if self.complete {
                "complete"
            } else {
                "headers/partial"
            };
            l.push(
                next(),
                None,
                "HTTP",
                if self.status == 0 || self.status >= 400 || self.interrupted {
                    "ERROR"
                } else {
                    "INFO"
                },
                format!(
                    "{}  {}  {}  {}ms  HTTP {}  {} B  {state}  cache={}",
                    self.method,
                    self.host,
                    self.purpose,
                    self.start.elapsed().as_millis(),
                    self.status,
                    self.bytes,
                    if self.status == 304 {
                        "validated"
                    } else {
                        "unknown"
                    }
                ),
            )
        });
    }
}
