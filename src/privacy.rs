//! Windows account-bound credential storage. No plaintext fallback on writes.
use serde::{Deserialize, Deserializer, Serializer};
use std::io;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

const PREFIX: &str = "gs-dpapi-v1:";
const LOCKED: &str = "Windows could not unlock these Gameshelf credentials.";
const SESSION_PATHS: [&str; 2] = [
    "epic-connection/config/user.json",
    "gog-connection/token.json",
];

fn transform(data: &[u8], protect: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: input lives through the synchronous call. DPAPI allocates the
    // output via LocalAlloc. No machine-wide key and no UI on a worker thread.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err(io::Error::other(LOCKED));
        }
        let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let copy = bytes.to_vec();
        if !protect {
            for b in bytes {
                std::ptr::write_volatile(b, 0);
            }
        }
        LocalFree(output.pbData.cast());
        Ok(copy)
    }
}
fn seal(bytes: &[u8]) -> io::Result<String> {
    Ok(format!("{PREFIX}{}", hex::encode(transform(bytes, true)?)))
}
fn open(value: &str) -> io::Result<String> {
    let Some(s) = value.strip_prefix(PREFIX) else {
        return Ok(value.to_owned());
    };
    let encrypted = hex::decode(s).map_err(|_| io::Error::other(LOCKED))?;
    String::from_utf8(transform(&encrypted, false)?).map_err(|_| io::Error::other(LOCKED))
}

pub fn serialize<S: Serializer>(value: &str, serializer: S) -> Result<S::Ok, S::Error> {
    if value.is_empty() {
        return serializer.serialize_str("");
    }
    serializer.serialize_str(&seal(value.as_bytes()).map_err(serde::ser::Error::custom)?)
}
pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    open(&String::deserialize(d)?).map_err(serde::de::Error::custom)
}

// Per-user, local deployment. Never embed confidential client values in the binary.
fn client_from_file(path: &Path, name: &str) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    if !raw.starts_with(PREFIX) {
        return None;
    }
    let doc: serde_json::Value = serde_json::from_str(&open(&raw).ok()?).ok()?;
    let value = doc.get(name)?.as_str()?;
    if value.is_empty() || value.contains(['\r', '\n']) {
        return None;
    }
    Some(value.to_owned())
}
pub fn store_client(name: &str) -> Result<String, String> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| client_from_file(&exe.with_file_name("Gameshelf.clients"), name))
        .ok_or_else(|| {
            "Store connection unavailable. Configure Gameshelf.clients for this Windows account."
                .into()
        })
}
pub fn read_session(path: &Path) -> io::Result<String> {
    open(&std::fs::read_to_string(path)?)
}
pub fn save_session(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let protected = seal(bytes)?;
    if open(&protected)?.as_bytes() != bytes {
        return Err(io::Error::other(LOCKED));
    }
    crate::storage::atomic_write_bytes(path, protected.as_bytes())
}

// Only upgrade recognized fields. Preserve unknown settings and older backups.
// A profile copied to a different Windows account must never get overwritten.
pub fn upgrade(dir: &Path) -> io::Result<()> {
    let mut result = upgrade_settings(dir);
    for name in SESSION_PATHS {
        let file = dir.join(name);
        if file.is_file() {
            result = result.and(upgrade_session(&file));
        }
    }
    result
}

fn upgrade_session(file: &Path) -> io::Result<()> {
    let raw = std::fs::read_to_string(file)?;
    if raw.starts_with(PREFIX) {
        open(&raw)?;
    } else {
        let doc: serde_json::Value =
            serde_json::from_str(&raw).map_err(|_| io::Error::other(LOCKED))?;
        if doc.get("access_token").is_some() || doc.get("refresh_token").is_some() {
            save_session(file, raw.as_bytes())?;
        }
    }
    Ok(())
}

fn upgrade_settings(dir: &Path) -> io::Result<()> {
    let file = dir.join("config.json");
    if !file.is_file() {
        return Ok(());
    }
    let mut doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file)?).map_err(|_| io::Error::other(LOCKED))?;
    let mut changed = false;
    for key in [
        "/steam/webApiKey",
        "/stores/xboxOpenxblKey",
        "/emulators/retroachievementsApiKey",
        "/wallpaperSearch/steamgriddbApiKey",
        "/ui/githubToken",
    ] {
        let Some(field) = doc.pointer_mut(key) else {
            continue;
        };
        let Some(value) = field.as_str().filter(|v| !v.is_empty()) else {
            continue;
        };
        if value.starts_with(PREFIX) {
            open(value)?;
            continue;
        }
        let encrypted = seal(value.as_bytes())?;
        if open(&encrypted)? != value {
            return Err(io::Error::other(LOCKED));
        }
        *field = encrypted.into();
        changed = true;
    }
    if changed {
        crate::storage::atomic_write_bytes(&file, &serde_json::to_vec_pretty(&doc)?)?;
    }
    Ok(())
}

// Logs accept only a closed vocabulary of lifecycle events and numeric
// measurements. Unknown messages, including free-form errors, never enter a sink.
pub fn diagnostic(msg: &str) -> String {
    let prefixes = [
        "Starting Gameshelf (fullscreen=",
        "Fast cache loaded in ",
        "First GPU frame rendered in ",
        "Background scan completed: ",
        "Migrated ",
        "Force-closed active game PID ",
    ];
    if let Some(prefix) = prefixes.iter().find(|p| msg.starts_with(**p)) {
        let tail = &msg[prefix.len()..];
        if tail
            .split(|c: char| !c.is_ascii_alphanumeric())
            .all(|part| {
                part.is_empty()
                    || part.parse::<u64>().is_ok()
                    || matches!(
                        part,
                        "true"
                            | "false"
                            | "En"
                            | "It"
                            | "lang"
                            | "ms"
                            | "games"
                            | "shelves"
                            | "emulators"
                            | "files"
                            | "to"
                            | "GameshelfData"
                            | "backup"
                            | "saved"
                            | "as"
                            | "data"
                            | "old"
                            | "via"
                            | "controller"
                            | "quit"
                            | "combo"
                    )
            })
            && !tail.contains(['\r', '\n', '?', '/', '\\', '@'])
            && tail.len() < 125
        {
            return msg.to_owned();
        }
    }
    match msg {
        "Pre-warmed Steam silently in background"
        | "Entered True Sleep Mode (GPU loop halted, cached textures freed)"
        | "Exited True Sleep Mode" => msg.into(),
        _ => "[redacted event]".into(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn s01_settings_and_sessions_roundtrip_only_as_protected_data() {
        let mut cfg = crate::model::AppConfig::default();
        for field in [
            &mut cfg.steam.web_api_key,
            &mut cfg.wallpaper_search.steamgriddb_api_key,
            &mut cfg.ui.github_token,
            &mut cfg.stores.xbox_openxbl_key,
            &mut cfg.emulators.retroachievements_api_key,
        ] {
            *field = "fake-token-9A".into()
        }
        let s = serde_json::to_string(&cfg).unwrap();
        assert_eq!(s.matches(PREFIX).count(), 5);
        assert!(!s.contains("fake-token"));
        let loaded: crate::model::AppConfig = serde_json::from_str(&s).unwrap();
        assert_eq!(loaded.ui.github_token, "fake-token-9A");
        assert!(open("gs-dpapi-v1:invalid").is_err());
        let root = std::env::temp_dir().join(format!(
            "gs-private-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("config.json");
        std::fs::write(&file, r#"{"ui":{"githubToken":"fake-token"},"unknown":7}"#).unwrap();
        let session = root.join(SESSION_PATHS[0]);
        std::fs::create_dir_all(session.parent().unwrap()).unwrap();
        let raw = r#"{"refresh_token":"fake-token"}"#;
        std::fs::write(&session, raw).unwrap();
        upgrade(&root).unwrap();
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(!before.contains("fake-token"));
        assert!(!std::fs::read_to_string(&session)
            .unwrap()
            .contains("fake-token"));
        assert_eq!(read_session(&session).unwrap(), raw);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&before).unwrap()["unknown"],
            7
        );
        upgrade(&root).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        std::fs::remove_file(session).unwrap();
        std::fs::remove_file(file).unwrap();
        for dir in ["epic-connection/config", "epic-connection", ""] {
            std::fs::remove_dir(root.join(dir)).unwrap();
        }
    }
    #[test]
    fn s01_app_client_file_never_accepts_plaintext() {
        let path = std::env::temp_dir().join(format!(
            "gs-clients-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let raw = br#"{"epic":"Basic fake","gog":"synthetic"}"#;
        std::fs::write(&path, raw).unwrap();
        assert!(client_from_file(&path, "epic").is_none());
        save_session(&path, raw).unwrap();
        assert_eq!(
            client_from_file(&path, "epic").as_deref(),
            Some("Basic fake")
        );
        assert_eq!(client_from_file(&path, "gog").as_deref(), Some("synthetic"));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn s01_unstructured_input_never_reaches_diagnostics() {
        for value in [
            "https://service.test/login?token=fake",
            "Authorization: Bearer fake",
            "Guard 56XY7",
            "First GPU frame rendered in 8 ms\npassword=secret",
            "fake",
        ] {
            assert_eq!(diagnostic(value), "[redacted event]");
        }
        assert_eq!(
            diagnostic("First GPU frame rendered in 36 ms"),
            "First GPU frame rendered in 36 ms"
        );
    }
}
