//! Single boundary for Gameshelf HTTP. No URLs, payloads or reqwest
//! errors are passed to diagnostics, even if a request cannot be built.
use reqwest::{IntoUrl, StatusCode, Url};
use serde::{de::DeserializeOwned, Serialize};
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MAX_BODY: usize = 24 * 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;
static OFFLINE: OnceLock<bool> = OnceLock::new();
static AUDIT: OnceLock<Mutex<(std::fs::File, Instant, u32)>> = OnceLock::new();

#[cfg(test)]
thread_local! {static FORCE_OFFLINE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
#[cfg(test)]
pub fn with_offline(f: impl FnOnce()) {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            FORCE_OFFLINE.set(self.0)
        }
    }
    let _reset = Reset(FORCE_OFFLINE.replace(true));
    f()
}
pub fn offline() -> bool {
    #[cfg(test)]
    if FORCE_OFFLINE.get() {
        return true;
    }

    *OFFLINE.get_or_init(|| {
        std::env::args_os().any(|a| a == "--offline") || marker("Gameshelf.offline")
    })
}
fn marker(name: &str) -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}
#[cfg(test)]
pub fn start_audit(path: &std::path::Path, offline: bool) {
    OFFLINE.set(offline).unwrap();
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .unwrap();
    assert!(AUDIT.set(Mutex::new((file, Instant::now(), 0))).is_ok());
}

pub fn start() {
    if !(std::env::args_os().any(|a| a == "--trace-network") || marker("Gameshelf.trace-network")) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let filename = format!(
        "network-{}-{}.tsv",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        std::process::id()
    );
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(exe.with_file_name(filename))
    else {
        return;
    };
    let _ = writeln!(file, "ms\towner\tpurpose\tmethod\thost\tstate");
    let _ = AUDIT.set(Mutex::new((file, Instant::now(), 0)));
    event(
        "startup",
        "-",
        "-",
        if offline() { "offline" } else { "online" },
    );
}
pub fn event(purpose: &'static str, method: &str, host: &str, state: &'static str) {
    let Some(mut log) = AUDIT.get().and_then(|a| a.lock().ok()) else {
        return;
    };
    if log.2 >= 5000 {
        return;
    }
    log.2 += 1;
    let ms = log.1.elapsed().as_millis();
    let host = if HOSTS.contains(&host) { host } else { "-" };
    let method = match method {
        "GET" | "PATCH" | "POST" => method,
        _ => "-",
    };
    let _ = writeln!(
        log.0,
        "{ms}\tGameshelf\t{purpose}\t{method}\t{host}\t{state}"
    );
}
const HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
    "api.steampowered.com",
    "store.steampowered.com",
    "steamcommunity.com",
    "cdn.akamai.steamstatic.com",
    "shared.akamai.steamstatic.com",
    "shared.cloudflare.steamstatic.com",
    "shared.steamstatic.com",
    "cdn.cloudflare.steamstatic.com",
    "cdn.steamstatic.com",
    "account-public-service-prod03.ol.epicgames.com",
    "library-service.live.use1a.on.epicgames.com",
    "catalog-public-service-prod06.ol.epicgames.com",
    "www.epicgames.com",
    "store-site-backend-static.ak.epicgames.com",
    "xbl.io",
    "auth.gog.com",
    "embed.gog.com",
    "catalog.gog.com",
    "images.gog-statics.com",
    "retroachievements.org",
    "media.retroachievements.org",
    "www.steamgriddb.com",
    "cdn2.steamgriddb.com",
    "en.wikipedia.org",
    "it.wikipedia.org",
    "upload.wikimedia.org",
    "wallhaven.cc",
    "w.wallhaven.cc",
    "searching.nintendo-europe.com",
    "thumbnails.libretro.com",
    "www.zeldadungeon.net",
];
fn standard(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| {
            host.contains('.')
                && !host.ends_with(".local")
                && host.parse::<std::net::IpAddr>().is_err()
                && !host.contains(':')
        })
}
pub fn safe_url(url: &Url) -> bool {
    standard(url)
        && !url.query_pairs().any(|(key, _)| {
            matches!(
                key.to_ascii_lowercase().as_str(),
                "token"
                    | "key"
                    | "api_key"
                    | "apikey"
                    | "clientsecret"
                    | "accesskey"
                    | "authorization"
                    | "auth_token"
                    | "id_token"
                    | "refresh"
                    | "pwd"
                    | "pass"
                    | "steamguard"
                    | "access_token"
                    | "refresh_token"
                    | "password"
                    | "client_secret"
                    | "code"
                    | "authorizationcode"
                    | "y"
                    | "auth"
                    | "guard"
            )
        })
}
pub fn web_link(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|url| safe_url(&url))
}

#[derive(Clone)]
pub struct Client(reqwest::Client, &'static str);
pub struct Builder(reqwest::ClientBuilder, &'static str);
pub struct Request(reqwest::RequestBuilder, &'static str);
pub struct Response(
    reqwest::Response,
    #[cfg(feature = "developer")] Option<crate::developer::events::Ticket>,
);

pub(crate) fn known_host(host: &str) -> &'static str {
    HOSTS.iter().copied().find(|h| *h == host).unwrap_or("-")
}
impl Client {
    pub fn builder(purpose: &'static str) -> Builder {
        // Never forward credentials through a redirect. The sole automatic
        // cross-origin redirect is the public release download to GitHub's CDN.
        let policy = reqwest::redirect::Policy::custom(|attempt| {
            let next = attempt.url();
            let hops = attempt.previous();
            if hops.len() < 4
                && standard(next)
                && hops.first().is_some_and(|first| {
                    first.host_str() == Some("github.com")
                        && first
                            .path()
                            .starts_with("/Fuocopi/Gameshelf/releases/download/")
                        && matches!(
                            next.host_str(),
                            Some(
                                "release-assets.githubusercontent.com"
                                    | "objects.githubusercontent.com"
                            )
                        )
                })
            {
                event(
                    "public-update",
                    "GET",
                    next.host_str().unwrap_or("-"),
                    "redirect",
                );
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        Builder(
            reqwest::Client::builder()
                .https_only(true)
                .referer(false)
                .redirect(policy)
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(15)),
            purpose,
        )
    }
    pub fn get(&self, u: impl IntoUrl) -> Request {
        Request(self.0.get(u), self.1)
    }
    pub fn post(&self, u: impl IntoUrl) -> Request {
        Request(self.0.post(u), self.1)
    }
    pub fn patch(&self, u: impl IntoUrl) -> Request {
        Request(self.0.patch(u), self.1)
    }
}
impl Builder {
    pub fn user_agent(self, s: impl AsRef<str>) -> Self {
        Self(self.0.user_agent(s.as_ref()), self.1)
    }
    pub fn timeout(self, d: Duration) -> Self {
        Self(self.0.timeout(d), self.1)
    }
    pub fn build(self) -> Result<Client> {
        if offline() {
            event(self.1, "-", "-", "blocked");
            return Err("Offline mode");
        }
        self.0
            .build()
            .map(|c| Client(c, self.1))
            .map_err(|_| "HTTP client unavailable")
    }
}
// Authentication and write requests are pinned to each integration's
// destinations. Allowing a public asset host never authorizes it for secrets.
fn sensitive_destination(purpose: &str, host: &str, method: &str) -> bool {
    matches!(
        (purpose, host, method),
        ("github", "api.github.com", "GET" | "PATCH")
            | ("steam-library", "api.steampowered.com", "GET")
            | ("art-and-catalog", "www.steamgriddb.com", "GET")
            | ("store-sync" | "achievements", "xbl.io", "GET")
            | (
                "achievements",
                "retroachievements.org"
                    | "www.epicgames.com"
                    | "store-site-backend-static.ak.epicgames.com",
                "POST"
            )
            | (
                "store-sync",
                "account-public-service-prod03.ol.epicgames.com" | "auth.gog.com",
                "POST"
            )
            | (
                "store-sync",
                "library-service.live.use1a.on.epicgames.com"
                    | "catalog-public-service-prod06.ol.epicgames.com"
                    | "embed.gog.com",
                "GET"
            )
    )
}
impl Request {
    pub fn header(self, k: &'static str, v: impl AsRef<str>) -> Self {
        Self(self.0.header(k, v.as_ref()), self.1)
    }
    pub fn bearer_auth(self, v: impl std::fmt::Display) -> Self {
        Self(self.0.bearer_auth(v), self.1)
    }
    pub fn form<T: Serialize + ?Sized>(self, v: &T) -> Self {
        Self(self.0.form(v), self.1)
    }
    pub fn json<T: Serialize + ?Sized>(self, v: &T) -> Self {
        Self(self.0.json(v), self.1)
    }
    pub fn query<T: Serialize + ?Sized>(self, v: &T) -> Self {
        Self(self.0.query(v), self.1)
    }
    pub async fn send(self) -> Result<Response> {
        let (client, req) = self.0.build_split();
        let mut req = req.map_err(|_| "Invalid request")?;
        let url = req.url();
        if offline() || !safe_url(url) {
            return Err("Blocked request");
        }
        let host = url.host_str().ok_or("Missing HTTPS host")?;
        let method = req.method().as_str();
        let credentials = ["authorization", "x-authorization", "x-webapi-key", "cookie"];
        if (credentials.iter().any(|k| req.headers().contains_key(*k)) || method != "GET")
            && !sensitive_destination(self.1, host, method)
        {
            return Err("Unknown service");
        }
        let purpose = self.1;
        event(purpose, method, host, "request");
        let known = known_host(host);
        #[cfg(feature = "developer")]
        let mut ticket = crate::developer::events::Ticket::start(known, purpose, method);
        let method = req.method().clone();
        for key in credentials {
            if let Some(value) = req.headers_mut().get_mut(key) {
                value.set_sensitive(true)
            }
        }
        let result = client.execute(req).await;
        event(
            purpose,
            method.as_str(),
            known,
            match &result {
                Ok(resp) if resp.status().is_success() => "success",
                Ok(_) => "http-error",
                Err(_) => "transport-error",
            },
        );
        let resp = result.map_err(|_| "Service unavailable")?;
        #[cfg(feature = "developer")]
        if let Some(t) = ticket.as_mut() {
            t.status = resp.status().as_u16();
        }
        if resp.status().is_redirection() {
            return Err("Unexpected redirect");
        }
        Ok(Response(
            resp,
            #[cfg(feature = "developer")]
            ticket,
        ))
    }
}
impl Response {
    pub fn status(&self) -> StatusCode {
        self.0.status()
    }
    pub async fn chunk(&mut self) -> Result<Option<Vec<u8>>> {
        let result = self.0.chunk().await;
        #[cfg(feature = "developer")]
        if let Some(t) = self.1.as_mut() {
            match &result {
                Ok(Some(chunk)) => t.bytes += chunk.len() as u64,
                Ok(None) => t.complete = true,
                Err(_) => t.interrupted = true,
            }
        }
        result
            .map(|c| c.map(|b| b.to_vec()))
            .map_err(|_| "Interrupted response")
    }
    pub async fn bytes(mut self) -> Result<Vec<u8>> {
        if !self.status().is_success() {
            return Err("Service rejected request");
        }
        if self.0.content_length().unwrap_or(0) > MAX_BODY as u64 {
            return Err("Response too large");
        }
        let mut buf = Vec::new();
        while let Some(c) = self.chunk().await? {
            if buf.len() + c.len() > MAX_BODY {
                return Err("Response too large");
            }
            buf.extend_from_slice(&c)
        }
        Ok(buf)
    }
    pub async fn text(self) -> Result<String> {
        String::from_utf8(self.bytes().await?).map_err(|_| "Invalid text response")
    }
    pub async fn json<T: DeserializeOwned>(self) -> Result<T> {
        serde_json::from_slice(&self.bytes().await?).map_err(|_| "Invalid JSON response")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn s01_headers_and_form_fields_stay_out_of_urls() {
        let client = super::Client::builder("store-sync").build().unwrap();
        let req = client
            .post("https://auth.gog.com/token")
            .form(&[
                ("code", "auth-synthetic"),
                ("client_secret", "secret-synthetic"),
            ])
            .header("Authorization", "Bearer token-synthetic")
            .0
            .build()
            .unwrap();
        assert_eq!(req.url().as_str(), "https://auth.gog.com/token");
        assert!(req.body().is_some());
        assert!(req.headers().contains_key("authorization"));
    }

    #[test]
    fn s01_restricts_credentials_to_provider() {
        assert!(!super::sensitive_destination("github", "github.com", "GET"));
        assert!(!super::sensitive_destination(
            "steam-library",
            "api.github.com",
            "GET"
        ));
        assert!(!super::sensitive_destination(
            "art-and-catalog",
            "cdn2.steamgriddb.com",
            "GET"
        ));
        assert!(super::sensitive_destination(
            "steam-library",
            "api.steampowered.com",
            "GET"
        ));
        assert!(super::sensitive_destination(
            "store-sync",
            "auth.gog.com",
            "POST"
        ));
    }
    #[test]
    fn s01_rejects_plaintext_and_credential_urls() {
        for raw in [
            "http://example.org",
            "https://user:fake@example.org",
            "https://service.test/?%6bey=secret",
            "https://host.test/?refresh_token=synthetic",
            "https://127.0.0.1/",
            "file:///c:/test",
        ] {
            assert!(!super::web_link(raw))
        }
        assert!(super::web_link(
            "https://store.steampowered.com/api/appdetails?appids=123"
        ));
    }
}
