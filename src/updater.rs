use serde::Deserialize;
use sha2::{Digest, Sha256};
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
    pub digest: Option<String>,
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
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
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
    let client = crate::net::Client::builder("github")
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
    let exe_asset = rel.assets.iter().find(|asset| {
        asset.name.eq_ignore_ascii_case("gameshelf.exe")
            && trusted_release(
                &rel.tag_name,
                &asset.browser_download_url,
                asset.size,
                asset.digest.as_deref(),
            )
            .is_some()
    });
    Ok(Some(ReleaseInfo {
        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag: rel.tag_name,
        notes: rel.body,
        html_url: format!("https://github.com/{GITHUB_REPO}/releases/latest"),
        asset_url: exe_asset.map(|a| a.browser_download_url.clone()),
        asset_size: exe_asset.map(|a| a.size),
        digest: exe_asset.and_then(|a| a.digest.clone()),
    }))
}

pub(crate) fn trusted_release(tag: &str, url: &str, size: u64, digest: Option<&str>) -> Option<[u8; 32]> {
    if !(500_000..=128 * 1024 * 1024).contains(&size)
        || tag.is_empty()
        || tag.len() > 96
        || !tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        || matches!(tag, "." | "..")
    {
        return None;
    }
    let path = format!("https://github.com/{GITHUB_REPO}/releases/download/{tag}/");
    if !url
        .strip_prefix(&path)?
        .eq_ignore_ascii_case("gameshelf.exe")
    {
        return None;
    }
    hex::decode(digest?.strip_prefix("sha256:")?)
        .ok()?
        .try_into()
        .ok()
}

// This is the only route from downloaded bytes to executable replacement.
// Staging reads back the file, so an incomplete write cannot pass.
fn with_verified_update<T>(
    release: &ReleaseInfo,
    bytes: &[u8],
    run: impl FnOnce() -> T,
) -> Option<T> {
    let size = release.asset_size?;
    let expected = trusted_release(
        &release.tag,
        release.asset_url.as_deref()?,
        size,
        release.digest.as_deref(),
    )?;
    if bytes.len() as u64 != size
        || !bytes.starts_with(b"MZ")
        || Sha256::digest(bytes)[..] != expected
    {
        return None;
    }
    Some(run())
}

pub async fn download_and_apply_update<F: FnMut(UpdateProgress)>(
    release: ReleaseInfo,
    mut emit: F,
) {
    let Some(asset_url) = release.asset_url.as_deref() else {
        return;
    };
    let total_hint = release.asset_size.unwrap_or_default();
    if trusted_release(
        &release.tag,
        asset_url,
        total_hint,
        release.digest.as_deref(),
    )
    .is_none()
    {
        emit(UpdateProgress::Failed(
            "Unverified release metadata.".into(),
        ));
        return;
    }
    let Ok(cur_exe) = std::env::current_exe() else {
        emit(UpdateProgress::Failed(
            "Could not locate running executable.".to_string(),
        ));
        return;
    };
    if cur_exe
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("\\deps\\")
    {
        emit(UpdateProgress::Failed(
            "Self-update disabled in test binaries.".to_string(),
        ));
        return;
    }

    let client = match crate::net::Client::builder("github")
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

    let mut resp = match client.get(asset_url).send().await {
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

    let new_exe = cur_exe.with_extension("exe.new");
    let mut file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&new_exe)
    {
        Ok(f) => f,
        Err(e) => {
            emit(UpdateProgress::Failed(format!("Cannot stage update: {e}")));
            return;
        }
    };

    let mut downloaded: u64 = 0;
    let mut last_pct: Option<u8> = None;

    while let Some(chunk) = match resp.chunk().await {
        Ok(c) => c,
        Err(e) => {
            drop(file);
            let _ = fs::remove_file(&new_exe);
            emit(UpdateProgress::Failed(format!("Download interrupted: {e}")));
            return;
        }
    } {
        if downloaded + chunk.len() as u64 > total_hint {
            drop(file);
            let _ = fs::remove_file(&new_exe);
            emit(UpdateProgress::Failed("Unexpected update size.".into()));
            return;
        }
        if let Err(e) = file.write_all(&chunk) {
            drop(file);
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
    let synced = file.sync_all().is_ok();
    drop(file);
    if synced && downloaded == total_hint {
        if let Ok(bytes) = fs::read(&new_exe) {
            if with_verified_update(&release, &bytes, || {
                swap_and_start(&cur_exe, &new_exe, &mut emit)
            })
            .is_some()
            {
                return;
            }
        }
    }
    let _ = fs::remove_file(&new_exe);
    emit(UpdateProgress::Failed(
        "Update integrity check failed. The current version was kept.".into(),
    ));
}
fn swap_and_start(
    cur_exe: &std::path::Path,
    new_exe: &std::path::Path,
    emit: &mut impl FnMut(UpdateProgress),
) {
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
        let restored = fs::rename(cur_exe, new_exe)
            .and_then(|_| fs::rename(&old_exe, cur_exe))
            .is_ok();
        let status = if restored {
            let _ = fs::remove_file(new_exe);
            "Previous executable restored."
        } else {
            "Previous executable retained with the .old suffix."
        };
        emit(UpdateProgress::Failed(format!(
            "Could not relaunch: {e}. {status}"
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
            html_url: format!("https://github.com/{GITHUB_REPO}/issues/{}", raw.number),
        }
    }
}

pub async fn fetch_github_issues(token: Option<&str>) -> Result<Vec<GithubIssue>, String> {
    let client = crate::net::Client::builder("github")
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
    let client = crate::net::Client::builder("github")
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn s02_only_verified_repository_release_can_reach_fake_runner() {
        let mut bytes = vec![0u8; 500_000];
        bytes[..2].copy_from_slice(b"MZ");
        let good = ReleaseInfo {
            tag: "v1".into(),
            version: "1".into(),
            notes: String::new(),
            html_url: String::new(),
            asset_url: Some(format!(
                "https://github.com/{GITHUB_REPO}/releases/download/v1/Gameshelf.exe"
            )),
            asset_size: Some(bytes.len() as u64),
            digest: Some(format!("sha256:{:x}", Sha256::digest(&bytes))),
        };
        let mut calls = 0;
        for uri in [
            "https://example.test/Gameshelf.exe",
            "https://github.com/Fuocopi/Gameshelf/releases/download/v1/other.exe",
            "https://github.com/Fuocopi/Gameshelf/releases/download/v1/Gameshelf.exe?key=fake",
        ] {
            let mut bad = good.clone();
            bad.asset_url = Some(uri.into());
            assert!(with_verified_update(&bad, &bytes, || calls += 1).is_none());
        }
        let mut bad = good.clone();
        bad.digest = None;
        assert!(with_verified_update(&bad, &bytes, || calls += 1).is_none());
        assert!(with_verified_update(&good, &bytes[..499999], || calls += 1).is_none());
        bytes[40] ^= 1;
        assert!(with_verified_update(&good, &bytes, || calls += 1).is_none());
        assert_eq!(calls, 0);
        bytes[40] ^= 1;
        assert!(with_verified_update(&good, &bytes, || calls += 1).is_some());
        assert_eq!(calls, 1);
    }
}
