//! Steam-specific local evidence. This module owns VDF/log interpretation and probe timing.
use crate::downloads::{valid_id, Sample};
use crate::model::{DownloadSnapshot as Row, SteamConfig};
use crate::platform::windows;
use crate::scanners::steam;
use chrono::{Local, NaiveDateTime, TimeZone};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::{Duration, Instant, SystemTime},
};
#[derive(Default)]
pub(crate) struct Log {
    pub(crate) phases: HashMap<String, (String, i64)>,
    pub(crate) finished: HashMap<String, i64>,
    pub(crate) removed: HashSet<String>,
    pub(crate) rate: Option<(u64, u64)>,
}
pub(crate) fn parse_log(text: &str, now: i64) -> Log {
    let mut log = Log::default();
    for line in text.lines() {
        let Some((stamp, msg)) = line.split_once("] ") else {
            continue;
        };
        let Ok(local) =
            NaiveDateTime::parse_from_str(stamp.trim_start_matches('['), "%Y-%m-%d %H:%M:%S")
        else {
            continue;
        };
        let Some(at) = Local
            .from_local_datetime(&local)
            .single()
            .map(|t| t.timestamp())
        else {
            continue;
        };
        let age = now - at;
        if !(0..=86400).contains(&age) {
            continue;
        }
        if let Some(rate) = msg
            .strip_prefix("Current download rate: ")
            .and_then(|s| s.trim().strip_suffix(" Mbps"))
            .and_then(|s| s.parse::<f64>().ok())
        {
            if age <= 70 && rate.is_finite() && rate >= 0.0 {
                log.rate = Some(((rate * 125000.).round() as u64, age as u64));
            }
        }
        let Some((id, event)) = msg.strip_prefix("AppID ").and_then(|s| s.split_once(' ')) else {
            continue;
        };
        if !valid_id(id) || id == "228980" || event.contains("Workshop") {
            continue;
        }
        if event.starts_with("finished update,") {
            log.finished.insert(id.into(), at);
            continue;
        }
        let phase = if event.starts_with("finished uninstall")
            || event.starts_with("state changed : Uninstalled")
        {
            log.finished.remove(id);
            log.removed.insert(id.into());
            log.phases.remove(id);
            continue;
        } else if event.contains("(Suspended)") || event.contains("result Suspended") {
            "Paused"
        } else if event.starts_with("update canceled") {
            "Failed"
        } else if event.starts_with("update started")
            || event.starts_with("state changed : Update Required")
                && !event.contains("Update Started")
        {
            log.removed.remove(id);
            if event.contains("Update Queued") && !event.contains("Update Running") {
                "Queued"
            } else {
                "Preparing"
            }
        } else if let Some(flags) = event.strip_prefix("App update changed : ") {
            if flags.contains("Stopping") || flags == "None" {
                continue;
            }
            log.removed.remove(id);
            if flags.contains("Committing") {
                "Committing"
            } else if flags.contains("Verifying") || flags.contains("Validating") {
                "Verifying"
            } else if flags.contains("Preallocating") {
                "Preallocating"
            } else if flags.contains("Downloading") {
                "Downloading"
            } else if flags.contains("Staging") {
                "Staging"
            } else {
                "Preparing"
            }
        } else {
            continue;
        };
        log.phases.insert(id.into(), (phase.into(), at));
    }
    log
}
fn tail(root: &Path) -> Option<Log> {
    let mut f = fs::File::open(root.join("logs/content_log.txt")).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(65536))).ok()?;
    let mut buf = Vec::new();
    f.take(65536).read_to_end(&mut buf).ok()?;
    Some(parse_log(
        &String::from_utf8_lossy(&buf),
        Local::now().timestamp(),
    ))
}

// Steam's desktop console appends an App Update Info block for each
// +app_update_status request. Only consume a complete block belonging to the
// requested app. Never store console lines or read account/license fields.
#[derive(Default, Debug)]
pub(crate) struct Update {
    pub(crate) time: i64,
    pub(crate) phase: String,
    pub(crate) transfer: Option<(u64, u64)>,
    pub(crate) stage: Option<(u64, u64)>,
}
pub(crate) fn counter(raw: &str) -> Option<(u64, u64)> {
    let (a, b) = raw.split_whitespace().next()?.split_once('/')?;
    let (n, d) = (a.parse::<u64>().ok()?, b.parse::<u64>().ok()?);
    (d > 0 && n <= d).then_some((n, d))
}
pub(crate) fn status_block(text: &str, id: &str) -> Option<Update> {
    let mut current = None;
    let mut complete = None;
    let heading = format!("App Update Info {id} : No Error");
    for line in text.lines() {
        let Some((date, body)) = line.split_once("] ") else {
            continue;
        };
        if body.starts_with("App Update Info ") {
            current = None;
            if body.trim_end() == heading {
                let t = NaiveDateTime::parse_from_str(
                    date.trim_start_matches('['),
                    "%Y-%m-%d %H:%M:%S",
                )
                .ok()?;
                current = Some(Update {
                    time: Local.from_local_datetime(&t).single()?.timestamp(),
                    ..Default::default()
                });
            }
            continue;
        }
        let Some(block) = current.as_mut() else {
            continue;
        };
        let Some((k, v)) = body
            .trim()
            .strip_prefix("- ")
            .and_then(|s| s.split_once(':'))
        else {
            current = None;
            continue;
        };
        match k.trim() {
            "State flags" => {
                block.phase = if v.contains("Stopping") {
                    "Stopping"
                } else if v.contains("Committing") {
                    "Committing"
                } else if v.contains("Verifying") {
                    "Verifying"
                } else if v.contains("Downloading") {
                    "Downloading"
                } else if v.contains("Staging") {
                    "Staging"
                } else if v.contains("Preallocating") {
                    "Preallocating"
                } else if v.trim() == "None" {
                    // A tiny download may have finished between the manifest
                    // read and Steam's reply. Still wait for the installed ACF.
                    "Finishing"
                } else {
                    ""
                }
                .into();
            }
            "Downloading" => block.transfer = counter(v),
            "Staging" => block.stage = counter(v),
            "Committing"
                if block.phase == "Finishing"
                    && !block.transfer.is_some_and(|(done, total)| done == total) =>
            {
                current = None
            }
            "Committing" if !block.phase.is_empty() => complete = current.take(),
            _ => {}
        }
    }
    complete
}
fn recent_status(root: &Path, rows: &mut [Row]) {
    let Ok(mut f) = fs::File::open(root.join("logs/console_log.txt")) else {
        return;
    };
    let Ok(len) = f.metadata().map(|m| m.len()) else {
        return;
    };
    if f.seek(SeekFrom::Start(len.saturating_sub(32768))).is_err() {
        return;
    }
    let mut buf = Vec::new();
    if f.take(32768).read_to_end(&mut buf).is_err() {
        return;
    }
    let text = String::from_utf8_lossy(&buf);
    apply_status(&text, rows, Local::now().timestamp());
}

pub(crate) fn apply_status(text: &str, rows: &mut [Row], now: i64) {
    for row in rows
        .iter_mut()
        .filter(|d| !d.paused && !matches!(d.phase.as_str(), "Failed" | "Queued"))
    {
        let Some(b) = status_block(text, &row.appid) else {
            continue;
        };
        let age = now - b.time;
        if !(0..=35).contains(&age) || age as u64 > row.age_secs.unwrap_or_default() {
            continue;
        }
        if let Some((done, total)) = b.transfer {
            // Steam can revise the transfer total after it resolves depots.
            // A newer complete sample wins over a stale manifest estimate.
            if done < row.bytes_downloaded {
                continue;
            }
            row.bytes_downloaded = done;
            row.bytes_to_download = total;
            row.live_at = Some(b.time);
            row.age_secs = Some(age as u64);
            row.staged = b.stage.or(row.staged);
            row.phase = if done == total && b.phase == "Downloading" {
                if row.staged.is_some_and(|(a, b)| a < b) {
                    "Staging".into()
                } else {
                    "Finishing".into()
                }
            } else {
                b.phase
            };
        }
    }
}

fn request_status(root: &Path, rows: &[Row]) -> Option<Instant> {
    let mut args = Vec::new();
    // Batched, bounded refresh for active transfers only. Steam owns the queue.
    for row in rows
        .iter()
        .filter(|d| {
            !d.paused
                && matches!(
                    d.phase.as_str(),
                    "Downloading"
                        | "Preparing"
                        | "Started"
                        | "Staging"
                        | "Verifying"
                        | "Preallocating"
                )
                && valid_id(&d.appid)
        })
        .take(4)
    {
        args.extend(["+app_update_status", row.appid.as_str()]);
    }
    if args.is_empty() || !windows::desktop_active(root) {
        return None;
    }
    let path = root.join("logs/console_log.txt");
    let len = || fs::metadata(&path).map(|m| m.len()).unwrap_or_default();
    let before = len();
    let sent = Instant::now();
    if !windows::send_steam_command(root, &args, true) {
        return None;
    }
    // Read the reply on this tick, off the UI thread. The command echo
    // can precede the counters. Bound the wait even if logging is disabled.
    let waiting = Instant::now();
    while waiting.elapsed() < Duration::from_millis(240) {
        std::thread::sleep(Duration::from_millis(16));
        let current = len();
        if current < before || current.saturating_sub(before) > 400 {
            break;
        }
    }
    Some(sent)
}

pub(crate) fn scan(cfg: &SteamConfig, query: bool) -> Sample {
    let mut sample = Sample {
        started_at: Some(Instant::now()),
        ..Default::default()
    };
    if !cfg.enabled {
        return sample;
    }
    let Some(root) = steam::resolve_steam_path(cfg) else {
        return sample;
    };
    let log = tail(&root).unwrap_or_default();
    sample.removed = log.removed;
    let mut seen = HashSet::new();
    for library in steam::steam_library_folders(&root) {
        let apps = library.join("steamapps");
        let Ok(dir) = fs::read_dir(&apps) else {
            continue;
        };
        for entry in dir.flatten() {
            let filename = entry.file_name();
            let Some(id) = filename
                .to_str()
                .and_then(|s| s.strip_prefix("appmanifest_"))
                .and_then(|s| s.strip_suffix(".acf"))
                .filter(|s| valid_id(s))
            else {
                continue;
            };
            let Ok(raw) = fs::read_to_string(entry.path()) else {
                continue;
            };
            if !raw.trim_end().ends_with('}')
                || raw.matches('{').count() != raw.matches('}').count()
            {
                continue;
            }
            let tree = steam::parse_vdf(&raw);
            let Some(state) = tree.get("AppState") else {
                continue;
            };
            if state.get_str("appid") != Some(id) {
                continue;
            }
            let Some(flags) = state
                .get_str("StateFlags")
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            if flags & !8192 == 4 {
                if let Some(name) = state.get_str("installdir").filter(|s| {
                    !s.is_empty() && !s.contains(['/', '\\', ':']) && *s != ".." && *s != "."
                }) {
                    if fs::read_dir(apps.join("common").join(name))
                        .is_ok_and(|mut dir| matches!(dir.next(), Some(Ok(_))))
                    {
                        // A small download can finish between two scans. Require
                        // matching final counters before showing transfer size.
                        if let Some(total) = state
                            .get_str("BytesToDownload")
                            .and_then(|v| v.parse::<u64>().ok())
                            .filter(|&v| {
                                v > 0
                                    && state
                                        .get_str("BytesDownloaded")
                                        .and_then(|s| s.parse().ok())
                                        == Some(v)
                            })
                        {
                            sample.transfers.insert(id.to_owned(), total);
                            if let Some(&time) = log.finished.get(id) {
                                sample.recent.push((time, id.to_owned()));
                            }
                        }
                        sample
                            .ready
                            .insert(id.to_owned(), apps.to_string_lossy().to_string());
                    }
                }
                continue;
            }
            let Some(mut row) = steam::parse_steam_download_manifest(&raw, &apps) else {
                continue;
            };
            if !seen.insert(id.to_owned()) {
                continue;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            row.age_secs = modified.elapsed().ok().map(|d| d.as_secs());
            if let Some((phase, at)) = log.phases.get(id) {
                let timestamp = modified
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64;
                let recent = *at + 15 >= timestamp;
                if !row.paused
                    && (recent || (flags & 256 != 0 && phase == "Downloading"))
                    && (!matches!(row.phase.as_str(), "Finishing" | "Staging")
                        || matches!(phase.as_str(), "Paused" | "Verifying" | "Committing"))
                {
                    row.phase = phase.clone();
                    row.paused = phase == "Paused";
                }
            }
            sample.removed.remove(id);
            sample.rows.push(row);
        }
    }
    if !sample.rows.is_empty() {
        if query {
            sample.queried_at = request_status(&root, &sample.rows);
        }
        recent_status(&root, &mut sample.rows);
        sample.observed_at = Some(Instant::now());
        for row in &mut sample.rows {
            crate::download_trace::sample(row);
        }
    }
    if sample.rows.iter().any(|r| r.phase == "Downloading") {
        sample.rate = log.rate;
    }
    sample
        .rows
        .sort_by_key(|r| (r.paused, r.phase == "Queued", r.appid.clone()));
    sample
}
