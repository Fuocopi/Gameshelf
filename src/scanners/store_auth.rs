use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::model::StoreAuthProvider;
use crate::scanners::stores::{
    extract_epic_auth_code, extract_gog_auth_code, EPIC_LOGIN_URL, GOG_LOGIN_URL, STEAM_LOGIN_URL,
};

#[derive(Debug)]
enum AuthWindowEvent {
    Captured(String),
}

const MAX_CAPTURE: usize = 4 * 1024 * 1024;

pub fn parse_auth_window_args(args: &[String]) -> Option<StoreAuthProvider> {
    if args.len() != 3 || args[1] != "--auth-window" {
        return None;
    }
    match args[2].as_str() {
        "epic" => Some(StoreAuthProvider::Epic),
        "gog" => Some(StoreAuthProvider::Gog),
        "steam" => Some(StoreAuthProvider::Steam),
        _ => None,
    }
}

pub(super) fn trusted_origin(provider: StoreAuthProvider, raw: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    match (provider, url.host_str()) {
        (StoreAuthProvider::Gog, Some("embed.gog.com")) => url.path() == "/on_login_success",
        (StoreAuthProvider::Epic, Some("www.epicgames.com" | "epicgames.com")) => {
            url.path() == "/id/api/redirect"
        }
        (StoreAuthProvider::Steam, Some("steamcommunity.com")) => {
            url.path().trim_end_matches('/').ends_with("/games")
        }
        _ => false,
    }
}

fn capture(provider: StoreAuthProvider, origin: &str, body: &str) -> Option<String> {
    if body.len() > MAX_CAPTURE || !trusted_origin(provider, origin) {
        return None;
    }
    match provider {
        StoreAuthProvider::Gog => {
            let url = body.strip_prefix("URL:")?;
            if !trusted_origin(provider, url) {
                return None;
            }
            extract_gog_auth_code(url)
        }
        StoreAuthProvider::Epic => {
            let v = serde_json::from_str::<serde_json::Value>(body.strip_prefix("BODY:")?).ok()?;
            Some(v.get("authorizationCode")?.as_str()?.to_owned())
        }
        StoreAuthProvider::Steam => {
            let v = serde_json::from_str::<serde_json::Value>(body.strip_prefix("STEAM:")?).ok()?;
            let id = v.get("steamid")?.as_str()?;
            if id != "local" && (id.len() != 17 || !id.bytes().all(|n| n.is_ascii_digit())) {
                return None;
            }
            let games = v.get("games")?.as_array()?;
            if games.len() > 50000 {
                return None;
            }
            let clean: Vec<_> = games
                .iter()
                .filter_map(|row| {
                    let app = row.get("appid")?.as_str()?;
                    let name = row.get("name")?.as_str()?;
                    if !crate::downloads::valid_id(app) || name.len() > 512 {
                        return None;
                    }
                    Some(serde_json::json!({"appid":app,"name":name}))
                })
                .collect();
            Some(serde_json::json!({"steamid":id,"games":clean}).to_string())
        }
    }
}

pub fn extract_auth_code_for_provider(provider: StoreAuthProvider, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_CAPTURE {
        return None;
    }
    match provider {
        StoreAuthProvider::Epic => {
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                return trusted_origin(provider, trimmed)
                    .then(|| extract_epic_url_code_only(trimmed))
                    .flatten();
            }
            extract_epic_auth_code(trimmed)
        }
        StoreAuthProvider::Gog => extract_gog_auth_code(trimmed),
        StoreAuthProvider::Steam => {
            let body = trimmed.strip_prefix("STEAM:").unwrap_or(trimmed).trim();
            if body.len() == 32 && body.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(body.to_string());
            }
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
                let has_games = val
                    .get("games")
                    .or_else(|| val.get("rgGames"))
                    .and_then(|v| v.as_array())
                    .is_some();
                let has_key = val
                    .get("api_key")
                    .and_then(|v| v.as_str())
                    .map(|k| k.trim().len() == 32)
                    .unwrap_or(false);
                if has_games || has_key {
                    return Some(body.to_string());
                }
            }
            None
        }
    }
}

fn extract_epic_url_code_only(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "code" || k == "authorizationCode" {
                let clean = v.split('#').next().unwrap_or(v).trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn auth_capture_init_script(provider: StoreAuthProvider) -> String {
    let mode = match provider {
        StoreAuthProvider::Epic => "epic",
        StoreAuthProvider::Gog => "gog",
        StoreAuthProvider::Steam => "steam",
    };
    format!(
        r#"(function() {{
  if (window !== window.top || window.location.protocol !== "https:" || window.__gameshelfAuthInstalled) return;
  window.__gameshelfAuthInstalled = true;
  const mode = "{mode}";
  function tryExtract() {{
    try {{
      const href = String(window.location.href || "");
      if (mode === "gog") {{
        if (location.origin === "https://embed.gog.com" && location.pathname === "/on_login_success" && href.indexOf("code=") !== -1) {{
          window.ipc.postMessage("URL:" + href);
          return;
        }}
      }} else if (mode === "steam") {{
        if (location.origin === "https://steamcommunity.com" && href.indexOf("/login") === -1) {{
          if (href.indexOf("/games") !== -1) {{
            if (window.__gsSteamSent) return;
            const cfgEl = document.getElementById("gameslist_config");
            const rawList = cfgEl ? cfgEl.getAttribute("data-profile-gameslist") : null;
            if (rawList) {{
              const parsed = JSON.parse(rawList);
              const arr = Array.isArray(parsed.rgGames) ? parsed.rgGames : [];
              const games = arr
                .filter(g => g && g.appid && g.name)
                .map(g => ({{ appid: String(g.appid), name: String(g.name) }}));
              let steamid = (window.g_steamID && String(window.g_steamID)) || "";
              if (!steamid) {{
                const uiEl = document.getElementById("webui_config");
                const uiRaw = uiEl ? uiEl.getAttribute("data-userinfo") : null;
                if (uiRaw) {{
                  try {{ steamid = String(JSON.parse(uiRaw).steamid || ""); }} catch (_) {{}}
                }}
              }}
              if (!steamid) {{
                const m = href.match(/\/profiles\/(\d+)/);
                if (m) steamid = m[1];
              }}
              if (games.length > 0) {{
                window.__gsSteamSent = true;
                window.ipc.postMessage("STEAM:" + JSON.stringify({{ steamid: steamid || "local", games }}));
                return;
              }}
              window.__gsSteamEmptyTicks = (window.__gsSteamEmptyTicks || 0) + 1;
              if (window.__gsSteamEmptyTicks >= 12) {{
                window.__gsSteamSent = true;
                window.ipc.postMessage("STEAM:" + JSON.stringify({{ steamid: steamid || "local", games: [] }}));
                return;
              }}
            }}
          }} else if ((href.indexOf("/profiles/") !== -1 || href.indexOf("/id/") !== -1) && href.indexOf("/openid") === -1 && href.indexOf("/chat") === -1) {{
            let signedIn = Boolean(window.g_steamID) || Boolean(document.getElementById("account_pulldown"));
            if (!signedIn) {{
              const uiEl = document.getElementById("webui_config");
              const uiRaw = uiEl ? uiEl.getAttribute("data-userinfo") : null;
              if (uiRaw) {{
                try {{ signedIn = Boolean(JSON.parse(uiRaw).steamid); }} catch (_) {{}}
              }}
            }}
            if (signedIn && !sessionStorage.getItem("gs_steam_nav_games")) {{
              sessionStorage.setItem("gs_steam_nav_games", "1");
              window.location.href = "https://steamcommunity.com/my/games/?tab=all";
              return;
            }}
          }}
        }}
      }} else {{
        if (["https://www.epicgames.com","https://epicgames.com"].includes(location.origin) && location.pathname === "/id/api/redirect") {{
          const txt = document.body ? (document.body.innerText || document.body.textContent || "") : "";
          if (txt.trim().length > 0) {{
            window.ipc.postMessage("BODY:" + txt.trim());
            return;
          }}
        }}
      }}
    }} catch (_e) {{}}
  }}
  window.addEventListener("DOMContentLoaded", tryExtract);
  window.addEventListener("load", tryExtract);
  setInterval(tryExtract, 250);
}})();"#
    )
}

pub fn run_embedded_auth_window(provider: StoreAuthProvider) -> Result<(), String> {
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use wry::{WebContext, WebViewBuilder};

    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_PIPE};
    if crate::net::offline()
        || unsafe { GetFileType(std::io::stdout().as_raw_handle()) } != FILE_TYPE_PIPE
    {
        return Err("Missing private sign-in channel.".into());
    }
    let (title, login_url) = match provider {
        StoreAuthProvider::Epic => ("Gameshelf — Epic Games Sign In", EPIC_LOGIN_URL),
        StoreAuthProvider::Gog => ("Gameshelf — GOG Galaxy Sign In", GOG_LOGIN_URL),
        StoreAuthProvider::Steam => ("Gameshelf — Steam Sign In", STEAM_LOGIN_URL),
    };

    let profile_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("GameshelfData")
        .join("auth_webview");
    let _ = std::fs::create_dir_all(&profile_dir);

    let event_loop = EventLoopBuilder::<AuthWindowEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(560.0, 740.0))
        .build(&event_loop)
        .map_err(|e| format!("Failed to create sign-in window: {e}"))?;

    let proxy_nav = event_loop.create_proxy();
    let proxy_ipc = event_loop.create_proxy();
    let sent = Arc::new(AtomicBool::new(false));
    let sent_nav = sent.clone();
    let sent_ipc = sent.clone();

    let mut web_context = WebContext::new(Some(profile_dir));
    let _webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_incognito(true)
        .with_url(login_url)
        .with_initialization_script(&auth_capture_init_script(provider))
        .with_navigation_handler(move |url: String| {
            let Ok(parsed) = reqwest::Url::parse(&url) else {
                return false;
            };
            if parsed.scheme() != "https" {
                return false;
            }
            if !trusted_origin(provider, &url) {
                return true;
            }
            let candidate = match provider {
                StoreAuthProvider::Gog => extract_gog_auth_code(&url),
                StoreAuthProvider::Epic => extract_epic_url_code_only(&url),
                StoreAuthProvider::Steam => None,
            };
            if let Some(code) = candidate {
                if !sent_nav.swap(true, Ordering::SeqCst) {
                    let _ = proxy_nav.send_event(AuthWindowEvent::Captured(code));
                }
                return false;
            }
            true
        })
        .with_ipc_handler(move |req| {
            if let Some(code) = capture(provider, &req.uri().to_string(), req.body()) {
                if !sent_ipc.swap(true, Ordering::SeqCst) {
                    let _ = proxy_ipc.send_event(AuthWindowEvent::Captured(code));
                }
            }
        })
        .build(&window)
        .map_err(|e| format!("Failed to initialize WebView2 sign-in view: {e}"))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(AuthWindowEvent::Captured(code)) => {
                if code.len() <= MAX_CAPTURE {
                    let mut pipe = std::io::stdout().lock();
                    let _ = pipe.write_all(code.as_bytes()).and_then(|_| pipe.flush());
                }
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

pub async fn capture_store_auth_code(
    provider: StoreAuthProvider,
    cancel: Arc<AtomicBool>,
) -> Result<String, String> {
    let cur_exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve Gameshelf executable path: {e}"))?;
    if crate::net::offline() {
        return Err("Offline mode".into());
    }
    let provider_arg = match provider {
        StoreAuthProvider::Epic => "epic",
        StoreAuthProvider::Gog => "gog",
        StoreAuthProvider::Steam => "steam",
    };
    use tokio::io::AsyncReadExt;
    let mut child = tokio::process::Command::new(cur_exe)
        .args(["--auth-window", provider_arg])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "Could not open sign-in window.")?;
    let pipe = child.stdout.take().ok_or("Missing sign-in pipe")?;
    // Drain concurrently so a large Steam library cannot fill the pipe.
    let reader = tokio::spawn(async move {
        let mut bytes = Vec::new();
        pipe.take(MAX_CAPTURE as u64 + 1)
            .read_to_end(&mut bytes)
            .await?;
        Ok::<_, std::io::Error>(bytes)
    });
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst)
            || started.elapsed() > Duration::from_secs(600)
            || reader.is_finished()
        {
            if !reader.is_finished() || cancel.load(Ordering::SeqCst) {
                let _ = child.kill().await;
                reader.abort();
                return Err("Sign-in cancelled or timed out.".into());
            }
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let bytes = reader
        .await
        .ok()
        .and_then(Result::ok)
        .filter(|b| b.len() <= MAX_CAPTURE)
        .ok_or("Invalid sign-in response")?;
    let raw = std::str::from_utf8(&bytes).map_err(|_| "Invalid sign-in response")?;
    let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
    extract_auth_code_for_provider(provider, raw)
        .ok_or_else(|| "Sign-in closed before completion.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn s01_child_has_no_output_path_and_ipc_checks_origin() {
        let mut args = vec![
            "gameshelf.exe".into(),
            "--auth-window".into(),
            "epic".into(),
        ];
        assert_eq!(parse_auth_window_args(&args), Some(StoreAuthProvider::Epic));
        args.extend(["--auth-out".into(), "arbitrary.txt".into()]);
        assert_eq!(parse_auth_window_args(&args), None);
        let body = r#"BODY:{"authorizationCode":"synthetic"}"#;
        for origin in [
            "https://example.test/?www.epicgames.com/id/api/redirect",
            "http://www.epicgames.com/id/api/redirect",
            "https://www.epicgames.com.example.test/id/api/redirect",
            "https://www.epicgames.com/login",
        ] {
            assert!(capture(StoreAuthProvider::Epic, origin, body).is_none());
        }
        assert_eq!(
            capture(
                StoreAuthProvider::Epic,
                "https://www.epicgames.com/id/api/redirect",
                body
            )
            .as_deref(),
            Some("synthetic")
        );
        assert!(capture(
            StoreAuthProvider::Steam,
            "https://steamcommunity.com/my/games/",
            r#"STEAM:{"steamid":"../x","games":[]}"#
        )
        .is_none());
    }
    #[test]
    fn extract_auth_code_for_provider_handles_epic_json_and_gog_url() {
        assert_eq!(
            extract_auth_code_for_provider(
                StoreAuthProvider::Epic,
                r#"{"redirectUrl":null,"authorizationCode":"epic123xyz","sid":null}"#,
            ),
            Some("epic123xyz".to_string())
        );
        assert_eq!(
            extract_auth_code_for_provider(
                StoreAuthProvider::Epic,
                "https://www.epicgames.com/id/api/redirect?clientId=abc&responseType=code",
            ),
            None
        );
        assert_eq!(
            extract_auth_code_for_provider(
                StoreAuthProvider::Gog,
                "https://embed.gog.com/on_login_success?origin=client&code=gog999abc",
            ),
            Some("gog999abc".to_string())
        );
        assert_eq!(
            extract_auth_code_for_provider(
                StoreAuthProvider::Steam,
                "STEAM:{\"steamid\":\"76561198000000000\",\"games\":[{\"appid\":\"620\",\"name\":\"Portal 2\"}]}",
            ),
            Some("{\"steamid\":\"76561198000000000\",\"games\":[{\"appid\":\"620\",\"name\":\"Portal 2\"}]}".to_string())
        );
    }

    #[test]
    fn steam_init_script_completes_without_api_key_redirect() {
        let script = auth_capture_init_script(StoreAuthProvider::Steam);
        assert!(!script.contains("dev/apikey"));
        assert!(script.contains("STEAM:"));
    }
}
