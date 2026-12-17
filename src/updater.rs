use serde::Deserialize;
use std::cmp::Ordering;
use std::fs;
use std::io::Write;
use std::process::Command;
use std::time::Duration;

pub const GITHUB_REPO: &str = "Fuocopi/Gameshelf";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub notes: String,
    pub html_url: String,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Debug, Clone)]
pub enum UpdateProgress {
    Progress { downloaded: u64, total: u64 },
    ReadyToRestart,
    Failed(String),
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn parse_version_parts(raw: &str) -> ((u64, u64, u64), Option<Vec<String>>) {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let (core_str, pre_str) = match clean.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (clean, None),
    };
    let mut nums = core_str.split('.').map(|s| s.parse::<u64>().unwrap_or(0));
    let major = nums.next().unwrap_or(0);
    let minor = nums.next().unwrap_or(0);
    let patch = nums.next().unwrap_or(0);
    let pre = pre_str.map(|p| {
        p.split('.')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect()
    });
    ((major, minor, patch), pre)
}

fn cmp_prerelease(a: &[String], b: &[String]) -> Ordering {
    let max_len = a.len().max(b.len());
    for idx in 0..max_len {
        match (a.get(idx), b.get(idx)) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(sa), Some(sb)) => {
                let ord = match (sa.parse::<u64>(), sb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    _ => sa.cmp(sb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
    Ordering::Equal
}

/// Returns `true` when `candidate` represents a strictly newer SemVer (with pre-release support) than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (cur_core, cur_pre) = parse_version_parts(current);
    let (cand_core, cand_pre) = parse_version_parts(candidate);
    if cand_core != cur_core {
        return cand_core > cur_core;
    }
    match (cur_pre, cand_pre) {
        (None, None) => false,
        (None, Some(_)) => false,
        (Some(_), None) => true,
        (Some(a), Some(b)) => cmp_prerelease(&b, &a) == Ordering::Greater,
    }
}

pub fn summarize_release_notes(body: &str, max_lines: usize) -> String {
    let mut out = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("##") || trimmed.starts_with("---") {
            continue;
        }
        let clean = trimmed
            .trim_start_matches(['-', '*', '•', ' '])
            .replace("**", "");
        if !clean.is_empty() {
            out.push(clean);
            if out.len() >= max_lines {
                break;
            }
        }
    }
    out.join("\n")
}

/// Removes any leftover `.exe.old` binary left by a previous self-update.
pub fn cleanup_old_exe_on_startup() {
    if let Ok(cur) = std::env::current_exe() {
        let old = cur.with_extension("exe.old");
        if old.exists() {
            let _ = fs::remove_file(&old);
        }
        let staging = cur.with_extension("exe.new");
        if staging.exists() {
            let _ = fs::remove_file(&staging);
        }
    }
}

pub async fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Gameshelf/{APP_VERSION}"))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GitHub HTTP {}", resp.status().as_u16()));
    }
    let rel: GhRelease = resp.json().await.map_err(|e| e.to_string())?;
    if !is_newer_version(APP_VERSION, &rel.tag_name) {
        return Ok(None);
    }
    let exe_asset = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("gameshelf.exe"))
        .or_else(|| {
            rel.assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        });
    Ok(Some(ReleaseInfo {
        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag: rel.tag_name,
        notes: rel.body,
        html_url: if rel.html_url.is_empty() {
            format!("https://github.com/{GITHUB_REPO}/releases/latest")
        } else {
            rel.html_url
        },
        asset_url: exe_asset.map(|a| a.browser_download_url.clone()),
        asset_size: exe_asset.map(|a| a.size),
    }))
}

pub async fn download_and_apply_update<F: FnMut(UpdateProgress)>(asset_url: String, mut emit: F) {
    let Ok(cur_exe) = std::env::current_exe() else {
        emit(UpdateProgress::Failed("Could not locate running executable.".to_string()));
        return;
    };
    if cur_exe.to_string_lossy().to_ascii_lowercase().contains("\\deps\\") {
        emit(UpdateProgress::Failed("Self-update disabled in test binaries.".to_string()));
        return;
    }

    let client = match reqwest::Client::builder()
        .user_agent(format!("Gameshelf/{APP_VERSION}"))
        .timeout(Duration::from_secs(120))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            emit(UpdateProgress::Failed(e.to_string()));
            return;
        }
    };

    let mut resp = match client.get(&asset_url).send().await {
        Ok(r) => r,
        Err(e) => {
            emit(UpdateProgress::Failed(e.to_string()));
            return;
        }
    };
    if !resp.status().is_success() {
        emit(UpdateProgress::Failed(format!(
            "Download HTTP {}",
            resp.status().as_u16()
        )));
        return;
    }

    let total_hint = resp.content_length().unwrap_or(0);
    let new_exe = cur_exe.with_extension("exe.new");
    let mut file = match fs::File::create(&new_exe) {
        Ok(f) => f,
        Err(e) => {
            emit(UpdateProgress::Failed(format!("Cannot stage update: {e}")));
            return;
        }
    };

    let mut downloaded: u64 = 0;
    let mut header = [0u8; 2];
    let mut header_len = 0usize;
    let mut last_pct: Option<u8> = None;

    while let Some(chunk) = match resp.chunk().await {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&new_exe);
            emit(UpdateProgress::Failed(format!("Download interrupted: {e}")));
            return;
        }
    } {
        if header_len < 2 {
            for &b in chunk.iter().take(2 - header_len) {
                header[header_len] = b;
                header_len += 1;
            }
        }
        if let Err(e) = file.write_all(&chunk) {
            let _ = fs::remove_file(&new_exe);
            emit(UpdateProgress::Failed(format!("Disk write error: {e}")));
            return;
        }
        downloaded += chunk.len() as u64;
        if total_hint > 0 {
            let pct = ((downloaded * 100) / total_hint).min(100) as u8;
            if last_pct != Some(pct) {
                last_pct = Some(pct);
                emit(UpdateProgress::Progress {
                    downloaded,
                    total: total_hint,
                });
            }
        }
    }
    let _ = file.flush();
    drop(file);

    if downloaded < 500_000 || header_len < 2 || &header != b"MZ" {
        let _ = fs::remove_file(&new_exe);
        emit(UpdateProgress::Failed(
            "Downloaded file is not a valid Windows executable.".to_string(),
        ));
        return;
    }

    let old_exe = cur_exe.with_extension("exe.old");
    let _ = fs::remove_file(&old_exe);
    if let Err(e) = fs::rename(&cur_exe, &old_exe) {
        let _ = fs::remove_file(&new_exe);
        emit(UpdateProgress::Failed(format!(
            "Could not swap running executable: {e}"
        )));
        return;
    }
    if let Err(e) = fs::rename(&new_exe, &cur_exe) {
        let _ = fs::rename(&old_exe, &cur_exe);
        let _ = fs::remove_file(&new_exe);
        emit(UpdateProgress::Failed(format!(
            "Failed to finalize update: {e}"
        )));
        return;
    }

    if let Err(e) = Command::new(&cur_exe).spawn() {
        emit(UpdateProgress::Failed(format!(
            "Updated on disk, but relaunch failed: {e}"
        )));
        return;
    }
    emit(UpdateProgress::ReadyToRestart);
}

#[derive(Debug, Clone)]
pub struct GithubIssue {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: String,
    pub labels: Vec<String>,
    pub author: String,
    pub created_at: String,
    pub comments: u64,
    pub html_url: String,
}

#[derive(Debug, Deserialize)]
struct GhIssueApi {
    number: u64,
    title: String,
    #[serde(default)]
    body: Option<String>,
    state: String,
    #[serde(default)]
    labels: Vec<GhLabelApi>,
    #[serde(default)]
    user: Option<GhUserApi>,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    comments: u64,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    pull_request: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct GhLabelApi {
    name: String,
}

#[derive(Debug, Deserialize)]
struct GhUserApi {
    login: String,
}

impl From<GhIssueApi> for GithubIssue {
    fn from(raw: GhIssueApi) -> Self {
        Self {
            number: raw.number,
            title: raw.title,
            body: raw.body.unwrap_or_default(),
            state: raw.state,
            labels: raw.labels.into_iter().map(|l| l.name).collect(),
            author: raw.user.map(|u| u.login).unwrap_or_else(|| "user".into()),
            created_at: raw.created_at,
            comments: raw.comments,
            html_url: raw.html_url,
        }
    }
}

pub async fn fetch_github_issues(token: Option<&str>) -> Result<Vec<GithubIssue>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Gameshelf/{APP_VERSION}"))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/issues?state=all&per_page=50");
    let mut req = client
        .get(&url)
        .header("Accept", "application/vnd.github+json");
    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        req = req.header("Authorization", format!("Bearer {tok}"));
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GitHub HTTP {}", resp.status().as_u16()));
    }
    let items: Vec<GhIssueApi> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(items
        .into_iter()
        .filter(|it| it.pull_request.is_none())
        .map(GithubIssue::from)
        .collect())
}

pub async fn update_github_issue_state(
    number: u64,
    new_state: &str,
    token: &str,
) -> Result<GithubIssue, String> {
    let tok = token.trim();
    if tok.is_empty() {
        return Err("GitHub token is required to close or reopen issues.".to_string());
    }
    let client = reqwest::Client::builder()
        .user_agent(format!("Gameshelf/{APP_VERSION}"))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/issues/{number}");
    let body = serde_json::json!({ "state": new_state });
    let resp = client
        .patch(&url)
        .header("Accept", "application/vnd.github+json")
        .header("Authorization", format!("Bearer {tok}"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GitHub HTTP {}", resp.status().as_u16()));
    }
    let updated: GhIssueApi = resp.json().await.map_err(|e| e.to_string())?;
    Ok(GithubIssue::from(updated))
}
