//! Passive Steam diagnostics. Only counts, numeric IDs and monotonic times
//! cross this boundary. The monitor never dispatches a provider command.
use super::cases;
use crate::{model::DownloadSnapshot, provider_core::ProviderId};

pub(super) fn target(app: &super::GameshelfApp) -> Option<(u32, bool)> {
    if crate::net::offline()
        || !app.config.steam.enabled
        || app.tools.window.is_none()
        || app
            .tools
            .health
            .iter()
            .any(|c| c.source == super::GameSource::Steam && c.found == Some(false))
    {
        return None;
    }
    let g = app
        .current_game()
        .filter(|g| g.source == super::GameSource::Steam)?;
    let id = g
        .appid
        .as_deref()
        .filter(|id| crate::downloads::valid_id(id))?;
    let active = app
        .active_downloads
        .iter()
        .any(|r| r.provider == ProviderId::Steam && r.appid == id);
    if g.installed && !active {
        return None;
    }
    Some((id.parse().ok()?, active))
}

const LIMIT: usize = 512;
pub(super) const WINDOW_MS: u64 = 120_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    NextClick,
    Transfer,
    Replay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    User,
    Capacity,
    NextAttempt,
    Replay,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Distribution {
    pub n: usize,
    pub median: u64,
    pub p95: u64,
    pub max: u64,
}
impl Distribution {
    fn of(mut ms: Vec<u64>) -> Self {
        if ms.is_empty() {
            return Self::default();
        }
        ms.sort_unstable();
        let n = ms.len();
        let median = ms[(n - 1) / 2].midpoint(ms[n / 2]);
        Self {
            n,
            median,
            p95: ms[(95 * n).div_ceil(100) - 1],
            max: ms[n - 1],
        }
    }
    pub fn fields(&self) -> String {
        if self.n == 0 {
            return "0\t-\t-\t-".into();
        }
        format!("{}\t{}\t{}\t{}", self.n, self.median, self.p95, self.max)
    }
}

#[derive(Clone, Copy, Debug)]
struct Point {
    seq: u64,
    at: u64,
    worker: Option<u64>,
    view: Option<u64>,
    gap: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Focus {
    pub count: usize,
    pub first: Option<u64>,
}
impl Focus {
    fn seen(&mut self, time: u64) {
        self.count += 1;
        self.first.get_or_insert(time);
    }
}

#[derive(Clone, Debug)]
pub(super) struct Capture {
    pub mode: Mode,
    pub app: u32,
    pub op: Option<u64>,
    pub end: Option<End>,
    pub at: String,
    pub observer: bool,
    pub front: Focus,
    pub dialog: Focus,
    pub visible: Focus,
    pub install: Option<u64>,
    pub dispatches: usize,
    pub first_progress: Option<u64>,
    pub total: u64,
    pub bytes: u64,
    pub fresh: usize,
    pub repeated: usize,
    pub old: usize,
    pub breaks: usize,
    pub longest: u64,
    pub gaps_over_three: usize,
    pub console: usize,
    pub manifest: usize,
    pub now: u64,
    start: Option<u64>,
    segment: Option<u64>,
    previous: Option<u64>,
    stamp: Option<i64>,
    points: Vec<Point>,
}
impl Capture {
    pub fn new(mode: Mode, app: u32, observer: bool, now: u64) -> Self {
        Self {
            mode,
            app,
            op: None,
            end: None,
            at: if mode == Mode::Replay {
                "-".into()
            } else {
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
            },
            observer,
            front: Focus::default(),
            dialog: Focus::default(),
            visible: Focus::default(),
            install: None,
            dispatches: 0,
            first_progress: None,
            total: 0,
            bytes: 0,
            fresh: 0,
            repeated: 0,
            old: 0,
            breaks: 0,
            longest: 0,
            gaps_over_three: 0,
            console: 0,
            manifest: 0,
            now: 0,
            start: (mode != Mode::NextClick).then_some(now),
            segment: None,
            previous: None,
            stamp: None,
            points: Vec::new(),
        }
    }

    pub fn waiting(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }
    pub fn age(&self) -> Option<u64> {
        self.previous.map(|prev| self.now.saturating_sub(prev))
    }
    pub fn advance(&mut self, now: u64) {
        if self.end.is_none() {
            if let Some(start) = self.start {
                self.now = now.saturating_sub(start);
            }
        }
    }
    pub fn stop(&mut self, at: u64, end: End) {
        self.advance(at);
        self.end.get_or_insert(end);
    }
    pub fn focus(&mut self, stage: &str, at: u64) {
        if self.start.is_none() || self.end.is_some() || !self.observer {
            return;
        }
        self.advance(at);
        // Foreground changes are system observations, never proof of intent.
        match stage {
            "steam-front" => self.front.seen(self.now),
            "steam-dialog" => self.dialog.seen(self.now),
            "steam-visible" => self.visible.seen(self.now),
            _ => {}
        }
    }

    pub fn event(
        &mut self,
        at: u64,
        id: u32,
        op: u64,
        stage: &str,
        seq: u64,
        row: Option<&DownloadSnapshot>,
    ) {
        if self.end.is_some() || self.app != id {
            return;
        }
        if stage == "click" {
            if self.start.is_some() {
                self.stop(at, End::NextAttempt);
                return;
            }
            self.start = Some(at);
            self.op = Some(op);
        }
        if self.start.is_none() {
            return;
        }
        self.advance(at);
        if matches!(stage, "uninstall") {
            self.stop(at, End::NextAttempt);
            return;
        }
        if self.op.is_some_and(|expected| expected != op) {
            return;
        }
        if stage == "install" {
            self.op = Some(op);
            self.install.get_or_insert(self.now);
            self.dispatches += 1;
        }
        let Some(row) = row.filter(|r| r.provider == ProviderId::Steam && seq != 0) else {
            return;
        };
        match stage {
            "source" => {
                self.op.get_or_insert(op);
                if self.points.len() >= LIMIT {
                    self.stop(at, End::Capacity);
                    return;
                }
                let gap = self.progress(row);
                self.points.push(Point {
                    seq,
                    at: self.now,
                    worker: None,
                    view: None,
                    gap,
                });
            }
            "receive" | "view" => {
                // Out-of-order delivery must never be timed against another poll.
                if let Some(p) = self.points.iter_mut().rev().find(|p| p.seq == seq) {
                    if stage == "receive" {
                        p.worker.get_or_insert(self.now);
                    } else if p.worker.is_some() {
                        p.view.get_or_insert(self.now);
                    }
                }
            }
            _ => {}
        }
    }

    fn reset_segment(&mut self) {
        if self.previous.take().is_some() {
            self.breaks += 1
        }
        self.segment = None;
        self.stamp = None;
    }
    fn progress(&mut self, row: &DownloadSnapshot) -> Option<u64> {
        if row.paused || row.phase != "Downloading" {
            self.reset_segment();
            return None;
        }
        if row.age_secs.unwrap_or_default().max(row.stale_secs) >= 3
            || matches!((self.stamp,row.live_at),(Some(prev),Some(cur)) if cur<prev)
        {
            self.old += 1;
            return None;
        }
        if self.previous.is_some()
            && (self.total != row.bytes_to_download || row.bytes_downloaded < self.bytes)
        {
            self.reset_segment();
        }
        if self.previous.is_some() && self.bytes == row.bytes_downloaded {
            self.repeated += 1;
            return None;
        }
        if row.live_at.is_some() {
            self.console += 1
        } else {
            self.manifest += 1
        }
        self.bytes = row.bytes_downloaded;
        self.total = row.bytes_to_download;
        self.stamp = row.live_at;
        self.fresh += 1;
        if self.bytes > 0 {
            self.first_progress.get_or_insert(self.now);
        }
        let gap = self
            .previous
            .replace(self.now)
            .map(|p| self.now.saturating_sub(p));
        if gap.is_some_and(|d| d > 3000) {
            // Keep the observed gap in the distribution, but never count a
            // stall towards the required continuous observation window.
            self.gaps_over_three += 1;
            self.breaks += 1;
            self.segment = None;
        }
        let start = *self.segment.get_or_insert(self.now);
        self.longest = self.longest.max(self.now.saturating_sub(start));
        gap
    }

    pub fn samples(&self) -> usize {
        self.points.len()
    }
    // Latencies end when Downloads builds the card, before GPU presentation.
    pub fn metrics(&self) -> [Distribution; 4] {
        let series = |field: fn(&Point) -> Option<u64>| {
            Distribution::of(self.points.iter().filter_map(field).collect())
        };
        [
            series(|p| p.gap),
            series(|p| Some(p.worker?.saturating_sub(p.at))),
            series(|p| Some(p.view?.saturating_sub(p.worker?))),
            series(|p| Some(p.view?.saturating_sub(p.at))),
        ]
    }

    pub fn replay() -> Self {
        let mut capture = Self::new(Mode::Replay, 0, false, 0);
        let mut start = None;
        for (i, sample) in cases::reunion_samples().enumerate() {
            let [ms, bytes, total, delay, _, stamp] = sample;
            let at = ms - *start.get_or_insert(ms);
            let row = DownloadSnapshot {
                phase: "Downloading".into(),
                bytes_downloaded: bytes,
                bytes_to_download: total,
                live_at: Some(stamp as i64),
                ..Default::default()
            };
            capture.event(at, 0, 0, "source", i as u64 + 1, Some(&row));
            // The retained fixture contains only end-to-end delay.
            capture.points.last_mut().unwrap().view = Some(at + delay);
        }
        capture.op = None;
        capture.end = Some(End::Replay);
        capture
    }

    pub fn report(&self, client: &str) -> String {
        let [gap, worker, view, total] = self.metrics();
        let ms = |v: Option<u64>| v.map_or_else(|| "-".into(), |x| x.to_string());
        let client = if self.mode == Mode::Replay {
            "recorded".to_string()
        } else {
            super::health::version(client)
        };
        let name = match self.mode {
            Mode::NextClick => "NEXT_CLICK",
            Mode::Transfer => "TRANSFER",
            Mode::Replay => "REPLAY Reunion M1",
        };
        let mut result = format!(
            "GameShelf Steam trace\t{name}\nrevision\t{}\nclient\t{client}\nstart_utc\t{}\napp_id\t{}\noperation\t{}\nstate\t{}\nelapsed_ms\t{}\nfirst_nonzero_ms\t{}\n",
            cases::build(),self.at,if self.app==0{"-".into()}else{self.app.to_string()},ms(self.op),
            self.end.map_or_else(||if self.waiting(){"waiting".into()}else{"observing".into()},|s|format!("{s:?}")),
            self.now, ms(self.first_progress));
        if self.mode != Mode::Replay {
            result.push_str(&format!(
                "install_attempts\t{}\nfirst_install_ms\t{}\nfocus_observer\t{}\n",
                self.dispatches,
                ms(self.install),
                self.observer
            ));
        }
        if self.observer {
            for (name, f) in [
                ("steam_foreground", self.front),
                ("steam_dialog", self.dialog),
                ("steam_visible", self.visible),
            ] {
                result.push_str(&format!("{name}\t{}\tfirst_ms\t{}\n", f.count, ms(f.first)));
            }
        }
        result.push_str(&format!("samples\t{}\nfresh\t{}\nrepeated\t{}\nstale_or_old\t{}\nconsole\t{}\nmanifest\t{}\nlongest_segment_ms\t{}\nsegment_breaks\t{}\ngaps_over_3000ms\t{}\nbytes\t{}\ntotal_bytes\t{}\n",self.samples(),self.fresh,self.repeated,self.old,self.console,self.manifest,self.longest,self.breaks,self.gaps_over_three,self.bytes,self.total));
        result.push_str("stage\tcount\tmedian_ms\tp95_ms\tmax_ms\n");
        for (name, d) in [
            ("fresh_counter_gap", gap),
            ("source_to_receive", worker),
            ("receive_to_card", view),
            ("source_to_card", total),
        ] {
            result.push_str(&format!("{name}\t{}\n", d.fields()));
        }
        result.push_str("Card timing ends before GPU presentation. Focus events cannot establish intent. Manual verification required.\n");
        result
    }
}
