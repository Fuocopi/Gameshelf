//! Windows trust boundaries for the Epic launcher and Microsoft's App Installer.
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
    Security::{
        Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE},
        WinTrust::*,
    },
    Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
};
use winreg::{
    enums::{HKEY_CLASSES_ROOT, KEY_QUERY_VALUE},
    RegKey,
};

pub(crate) fn registration() -> Option<PathBuf> {
    let classes = RegKey::predef(HKEY_CLASSES_ROOT);
    let key = classes
        .open_subkey_with_flags("com.epicgames.launcher", KEY_QUERY_VALUE)
        .ok()?;
    key.get_raw_value("URL Protocol").ok()?;
    let command: String = classes
        .open_subkey_with_flags(
            r"com.epicgames.launcher\shell\open\command",
            KEY_QUERY_VALUE,
        )
        .ok()?
        .get_value("")
        .ok()?;
    let file = crate::launcher::epic_protocol_path(&command)?;
    file.is_file().then_some(file)
}

// Take the signer from the chain that Windows actually verified, not the
// executable's version metadata. No UI, network retrieval or trust overrides.
pub(crate) fn publisher(file: &Path) -> Option<String> {
    let wide: Vec<_> = file.as_os_str().encode_wide().chain([0]).collect();
    if wide[..wide.len() - 1].contains(&0) {
        return None;
    }
    // SAFETY: the UTF-16 path and file information outlive both calls. Windows
    // owns the chain until CLOSE. Only the copied subject leaves this scope.
    unsafe {
        let mut info: WINTRUST_FILE_INFO = std::mem::zeroed();
        info.cbStruct = std::mem::size_of_val(&info) as _;
        info.pcwszFilePath = wide.as_ptr();
        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = std::mem::size_of_val(&data) as _;
        data.dwUIChoice = WTD_UI_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut info;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let ok = WinVerifyTrustEx(null_mut(), &mut action, &mut data) == 0;
        let signer = (|| {
            if !ok || data.hWVTStateData.is_null() {
                return None;
            }
            let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
            if provider.is_null() {
                return None;
            }
            let signer = WTHelperGetProvSignerFromChain(provider, 0, 0, 0);
            if signer.is_null() {
                return None;
            }
            let cert = WTHelperGetProvCertFromChain(signer, 0).as_ref()?.pCert;
            if cert.is_null() {
                return None;
            }
            let mut buf = [0u16; 256];
            let n = CertGetNameStringW(
                cert,
                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                0,
                null(),
                buf.as_mut_ptr(),
                buf.len() as _,
            ) as usize;
            if n <= 1 || n >= buf.len() {
                return None;
            }
            String::from_utf16(&buf[..n - 1]).ok()
        })();
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrustEx(null_mut(), &mut action, &mut data);
        signer
    }
}
pub(crate) fn verified_launcher() -> bool {
    registration()
        .as_deref()
        .and_then(publisher)
        .is_some_and(|p| matches!(p.as_str(), "Epic Games Inc." | "Epic Games, Inc."))
}

/// Resolve the registered package family for this user, never search PATH,
/// the working directory or a user-supplied executable location.
pub(crate) fn winget() -> Option<PathBuf> {
    let family: Vec<_> = "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\0"
        .encode_utf16()
        .collect();
    let (mut count, mut length) = (0, 0);
    // SAFETY: the system fills an array of pointers into the second buffer.
    // Both are kept alive for every GetPackagePathByFullName call.
    unsafe {
        if GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            null_mut(),
            &mut length,
            null_mut(),
        ) != ERROR_INSUFFICIENT_BUFFER
            || count > 128
            || length > 65536
        {
            return None;
        }
        let mut names = vec![null_mut(); count as usize];
        let mut chars = vec![0u16; length as usize];
        if GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut length,
            chars.as_mut_ptr(),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        for name in names
            .into_iter()
            .take(count as usize)
            .filter(|p| !p.is_null())
        {
            let mut path = vec![0u16; 32768];
            let mut len = path.len() as u32;
            if GetPackagePathByFullName(name, &mut len, path.as_mut_ptr()) != ERROR_SUCCESS
                || len < 2
            {
                continue;
            }
            let exe =
                PathBuf::from(OsString::from_wide(&path[..len as usize - 1])).join("winget.exe");
            if exe.is_absolute()
                && exe.is_file()
                && publisher(&exe)
                    .is_some_and(|s| s == "Microsoft Corporation" || s == "Microsoft Windows")
            {
                return Some(exe);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsigned_program() {
        assert!(publisher(&std::env::current_exe().unwrap()).is_none());
    }
    #[test]
    #[ignore = "read-only check against an explicitly supplied local installer"]
    fn check_epic_installer() {
        let path = PathBuf::from(std::env::var_os("GAMESHELF_EPIC_TEST_PACKAGE").unwrap());
        assert_eq!(publisher(&path).as_deref(), Some("Epic Games Inc."));
        println!(
            "Registered Epic = {}, verified Epic = {}, trusted App Installer = {}",
            registration().is_some(),
            verified_launcher(),
            winget().is_some()
        );
    }
}
