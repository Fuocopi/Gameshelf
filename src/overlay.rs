use crate::model::{Lang, PopupCorner, PopupGlowLevel, SteamConfig};
use crate::scanners::steam;
use image::imageops::FilterType;
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static OVERLAY_QUEUE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RarityTier {
    UltraRare,
    Rare,
    Uncommon,
    Common,
}

/// Classifies achievement unlock percentage into a visual rarity tier.
pub fn rarity_tier(pct: Option<f32>) -> RarityTier {
    match pct {
        Some(p) if p < 5.0 => RarityTier::UltraRare,
        Some(p) if p < 15.0 => RarityTier::Rare,
        Some(p) if p < 40.0 => RarityTier::Uncommon,
        _ => RarityTier::Common,
    }
}

/// Returns `(r, g, b)` accent color for a rarity tier.
pub fn rarity_rgb(tier: RarityTier) -> (u8, u8, u8) {
    match tier {
        RarityTier::UltraRare => (251, 191, 36), // #fbbf24
        RarityTier::Rare => (167, 139, 250),     // #a78bfa
        RarityTier::Uncommon => (56, 189, 248),  // #38bdf8
        RarityTier::Common => (148, 163, 184),   // #94a3b8
    }
}

/// Returns localized display label for a rarity tier.
pub fn rarity_label(tier: RarityTier, lang: Lang) -> &'static str {
    match (tier, lang) {
        (RarityTier::UltraRare, Lang::It) => "ULTRA RARO",
        (RarityTier::UltraRare, Lang::En) => "ULTRA RARE",
        (RarityTier::Rare, Lang::It) => "RARO",
        (RarityTier::Rare, Lang::En) => "RARE",
        (RarityTier::Uncommon, Lang::It) => "NON COMUNE",
        (RarityTier::Uncommon, Lang::En) => "UNCOMMON",
        (RarityTier::Common, Lang::It) => "COMUNE",
        (RarityTier::Common, Lang::En) => "COMMON",
    }
}

#[derive(Debug, Clone)]
pub struct PopupRequest {
    pub title: String,
    pub description: String,
    pub platform: String,
    pub rarity_pct: Option<f32>,
    pub unlocked_count: usize,
    pub total_count: usize,
    pub corner: PopupCorner,
    pub lang: Lang,
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
    pub duration_ms: u64,
    pub glow: PopupGlowLevel,
    pub show_rarity: bool,
    pub show_desc: bool,
    pub show_bar: bool,
}

/// Loads a cached achievement icon from `ach-cache` resized to `42x42` RGBA if present on disk.
pub fn load_cached_icon_rgba(game_id: &str, ach_id: &str) -> Option<(u32, u32, Vec<u8>)> {
    let img = crate::achievement_icons::cached(game_id, ach_id, "")?;
    let resized = img.resize_exact(42, 42, FilterType::Triangle).to_rgba8();
    Some((42, 42, resized.into_raw()))
}

/// Downloads/reads an achievement icon by URL (caching in `ach-cache`) and returns `42x42` RGBA.
pub async fn fetch_icon_rgba_for_popup(
    game_id: &str,
    ach_id: &str,
    url: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    let img = crate::achievement_icons::Batch::default().load(game_id, ach_id, url).await?;
    let resized = img.resize_exact(42, 42, FilterType::Triangle).to_rgba8();
    Some((42, 42, resized.into_raw()))
}

/// Launches a native, anti-cheat-safe layered Win32 overlay popup matching approved `A1-2` + `M3`.
pub fn show_achievement_popup(req: PopupRequest) {
    let _ = std::thread::Builder::new()
        .name("gameshelf-ach-popup".to_string())
        .spawn(move || {
            let _guard = OVERLAY_QUEUE_LOCK.lock();
            #[cfg(windows)]
            win32_impl::run_popup(req);
        });
}

/// Suppresses or restores Steam and Xbox Game Bar achievement notifications cleanly with VDF backup.
pub fn apply_suppress_other_store_popups(
    steam_cfg: &SteamConfig,
    suppress: bool,
) -> Result<String, String> {
    let mut notes = Vec::new();

    if let Some(steam_root) = steam::resolve_steam_path(steam_cfg) {
        let userdata = steam_root.join("userdata");
        let target_val = if suppress { "0" } else { "1" };
        let mut updated_vdfs = 0usize;
        if let Ok(entries) = fs::read_dir(&userdata) {
            for entry in entries.flatten() {
                let vdf = entry.path().join("config").join("localconfig.vdf");
                if !vdf.is_file() {
                    continue;
                }
                let bak = entry.path().join("config").join("localconfig.vdf.gameshelf.bak");
                if !bak.exists() {
                    let _ = fs::copy(&vdf, &bak);
                }
                if let Ok(raw) = fs::read_to_string(&vdf) {
                    if let Some(patched) = patch_steam_notify_vdf(&raw, target_val) {
                        if fs::write(&vdf, patched).is_ok() {
                            updated_vdfs += 1;
                        }
                    }
                }
            }
        }
        if updated_vdfs > 0 {
            notes.push(format!("Steam ({updated_vdfs})"));
        }
    }

    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let notif_val: u32 = if suppress { 0 } else { 1 };
        let path = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\Microsoft.XboxGamingOverlay_8wekyb3d8bbwe!App";
        if let Ok((key, _)) = hkcu.create_subkey_with_flags(path, KEY_WRITE) {
            if key.set_value("Enabled", &notif_val).is_ok() {
                notes.push("Xbox Game Bar".to_string());
            }
        }
    }

    let running_note = is_steam_running();
    if notes.is_empty() {
        Ok(if suppress {
            if running_note {
                "Settings saved — click APPLY & RESTART STEAM so Steam stops showing pop-ups".to_string()
            } else {
                "Store notification settings updated".to_string()
            }
        } else {
            "Store notification defaults restored".to_string()
        })
    } else {
        let action = if suppress { "Suppressed" } else { "Restored" };
        if running_note {
            Ok(format!("{action}: {} (restart Steam to apply)", notes.join(" + ")))
        } else {
            Ok(format!("{action}: {}", notes.join(" + ")))
        }
    }
}

pub fn is_steam_running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(out) = std::process::Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq steam.exe", "/NH"])
            .creation_flags(0x0800_0000)
            .output()
        {
            let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            return stdout.contains("steam.exe");
        }
    }
    false
}

pub fn restart_steam_and_apply_suppression_blocking(
    steam_cfg: &SteamConfig,
    suppress: bool,
) -> Result<String, String> {
    if crate::net::offline() { return Err("Offline mode".into()); }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Some(steam_root) = steam::resolve_steam_path(steam_cfg) {
            let steam_exe = steam_root.join("steam.exe");
            if steam_exe.is_file() && is_steam_running() {
                let _ = std::process::Command::new(&steam_exe)
                    .args(["-shutdown"])
                    .creation_flags(0x0800_0000)
                    .spawn();
                for _ in 0..24 {
                    if !is_steam_running() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
            let summary = apply_suppress_other_store_popups(steam_cfg, suppress)?;
            if steam_exe.is_file() {
                let _ = std::process::Command::new(&steam_exe)
                    .args(["-silent"])
                    .spawn();
            }
            return Ok(summary);
        }
    }
    apply_suppress_other_store_popups(steam_cfg, suppress)
}

fn patch_steam_notify_vdf(raw: &str, value: &str) -> Option<String> {
    const KEYS: [&str; 4] = [
        "NotifyAchievement",
        "Notification_ShowIngame",
        "Notification_ShowIngameToast",
        "Notification_ShowAchievement",
    ];
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = raw.lines().map(|l| l.to_string()).collect();
    let mut found = [false; 4];
    let mut changed = false;

    for line in &mut lines {
        let trimmed = line.trim().to_string();
        for (idx, k) in KEYS.iter().enumerate() {
            let needle = format!("\"{k}\"");
            if trimmed.starts_with(&needle) {
                let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                *line = format!("{indent}\"{k}\"\t\t\"{value}\"");
                found[idx] = true;
                changed = true;
                break;
            }
        }
    }

    for i in 0..lines.len().saturating_sub(1) {
        if lines[i].trim().eq_ignore_ascii_case("\"friends\"") && lines[i + 1].trim() == "{" {
            let indent: String = lines[i + 1]
                .chars()
                .take_while(|c| c.is_whitespace())
                .collect();
            let mut insert_at = i + 2;
            for (idx, k) in KEYS.iter().enumerate() {
                if !found[idx] {
                    lines.insert(insert_at, format!("{indent}\t\"{k}\"\t\t\"{value}\""));
                    insert_at += 1;
                    changed = true;
                }
            }
            break;
        }
    }
    if changed {
        Some(lines.join(newline))
    } else {
        None
    }
}

#[cfg(windows)]
mod win32_impl {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
        SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
        DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE,
        DT_TOP, DT_VCENTER, DT_LEFT, FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC,
        HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics,
        PeekMessageW, RegisterClassExW, SetWindowPos, ShowWindow, TranslateMessage,
        UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, MSG, PM_REMOVE, SM_CXSCREEN,
        SM_CYSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSEXW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP,
    };

    const CARD_W: i32 = 388;
    const CARD_H: i32 = 86;
    const PAD: i32 = 18;
    const WIN_W: i32 = CARD_W + PAD * 2;
    const WIN_H: i32 = CARD_H + PAD * 2;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    #[inline]
    fn blend_pixel(dst: &mut [u8], idx: usize, r: u8, g: u8, b: u8, a: u8) {
        if a == 0 {
            return;
        }
        let sa = a as f32 / 255.0;
        let dr = dst[idx + 2] as f32;
        let dg = dst[idx + 1] as f32;
        let db = dst[idx] as f32;
        let da = dst[idx + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0001 {
            return;
        }
        let rr = (r as f32 * sa + dr * da * (1.0 - sa)) / out_a;
        let gg = (g as f32 * sa + dg * da * (1.0 - sa)) / out_a;
        let bb = (b as f32 * sa + db * da * (1.0 - sa)) / out_a;
        dst[idx] = bb.round().clamp(0.0, 255.0) as u8;
        dst[idx + 1] = gg.round().clamp(0.0, 255.0) as u8;
        dst[idx + 2] = rr.round().clamp(0.0, 255.0) as u8;
        dst[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    fn sd_rounded_rect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - r;
        let hy = h * 0.5 - r;
        let dx = (px - cx).abs() - hx;
        let dy = (py - cy).abs() - hy;
        let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
        let inside = dx.max(dy).min(0.0);
        outside + inside - r
    }

    fn draw_rounded_box(
        buf: &mut [u8],
        w: i32,
        x: f32,
        y: f32,
        bw: f32,
        bh: f32,
        r: f32,
        fill: (u8, u8, u8, u8),
        border_w: f32,
        border: (u8, u8, u8, u8),
    ) {
        let x0 = (x.floor() as i32 - 2).max(0);
        let y0 = (y.floor() as i32 - 2).max(0);
        let x1 = ((x + bw).ceil() as i32 + 2).min(w);
        let y1 = ((y + bh).ceil() as i32 + 2).min((buf.len() as i32) / (w * 4));
        for py in y0..y1 {
            for px in x0..x1 {
                let d = sd_rounded_rect(px as f32 + 0.5, py as f32 + 0.5, x, y, bw, bh, r);
                let idx = ((py * w + px) * 4) as usize;
                let fill_cov = (0.5 - d).clamp(0.0, 1.0);
                if fill_cov > 0.0 && fill.3 > 0 {
                    let fa = (fill.3 as f32 * fill_cov).round() as u8;
                    blend_pixel(buf, idx, fill.0, fill.1, fill.2, fa);
                }
                if border_w > 0.0 && border.3 > 0 {
                    let inner_d = d + border_w;
                    let outer_cov = (0.5 - d).clamp(0.0, 1.0);
                    let inner_cov = (0.5 - inner_d).clamp(0.0, 1.0);
                    let ring_cov = (outer_cov - inner_cov).clamp(0.0, 1.0);
                    if ring_cov > 0.0 {
                        let ba = (border.3 as f32 * ring_cov).round() as u8;
                        blend_pixel(buf, idx, border.0, border.1, border.2, ba);
                    }
                }
            }
        }
    }

    fn draw_trophy_fallback(buf: &mut [u8], w: i32, ox: i32, oy: i32, rgb: (u8, u8, u8)) {
        // Simple clean pixel-art/geometric cup silhouette (minimalistic, non-AI)
        let cx = ox + 21;
        let cy = oy + 21;
        for dy in -12..=12 {
            for dx in -12..=12 {
                let px = cx + dx;
                let py = cy + dy;
                let inside =
                    // Cup bowl
                    (dy >= -9 && dy <= 1 && dx.abs() <= (9 - ((dy + 9) / 3)))
                    // Stem
                    || (dy > 1 && dy <= 6 && dx.abs() <= 2)
                    // Base
                    || (dy > 6 && dy <= 9 && dx.abs() <= 6)
                    // Handles
                    || (dy >= -7 && dy <= -2 && dx.abs() >= 9 && dx.abs() <= 11);
                if inside {
                    let idx = ((py * w + px) * 4) as usize;
                    blend_pixel(buf, idx, rgb.0, rgb.1, rgb.2, 235);
                }
            }
        }
    }

    fn draw_text_onto_buf(
        hdc_scratch: HDC,
        scratch_bits: *mut u8,
        font: HFONT,
        text: &str,
        dst: &mut [u8],
        rx: i32,
        ry: i32,
        rw: i32,
        rh: i32,
        rgb: (u8, u8, u8),
        flags: u32,
    ) {
        let len = (WIN_W * WIN_H * 4) as usize;
        unsafe {
            std::ptr::write_bytes(scratch_bits, 0, len);
            let old_font = SelectObject(hdc_scratch, font as HGDIOBJ);
            SetBkMode(hdc_scratch, TRANSPARENT as i32);
            SetTextColor(hdc_scratch, 0x00FF_FFFF as COLORREF);
            let mut rect = RECT {
                left: rx,
                top: ry,
                right: rx + rw,
                bottom: ry + rh,
            };
            let wtext = wide(text);
            let char_count = wtext.len().saturating_sub(1) as i32;
            DrawTextW(hdc_scratch, wtext.as_ptr(), char_count, &mut rect, flags);
            SelectObject(hdc_scratch, old_font);

            let scratch_slice = std::slice::from_raw_parts(scratch_bits, len);
            for py in ry.max(0)..(ry + rh).min(WIN_H) {
                for px in rx.max(0)..(rx + rw).min(WIN_W) {
                    let idx = ((py * WIN_W + px) * 4) as usize;
                    let cov = scratch_slice[idx]
                        .max(scratch_slice[idx + 1])
                        .max(scratch_slice[idx + 2]);
                    if cov > 2 {
                        blend_pixel(dst, idx, rgb.0, rgb.1, rgb.2, cov);
                    }
                }
            }
        }
    }

    pub fn run_popup(req: PopupRequest) {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let cls_name = wide("GameshelfAchievementOverlay");
            let wnd_cls = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls_name.as_ptr(),
                hIconSm: null_mut(),
            };
            RegisterClassExW(&wnd_cls);

            let screen_w = GetSystemMetrics(SM_CXSCREEN).max(800);
            let screen_h = GetSystemMetrics(SM_CYSCREEN).max(600);
            let margin = 28;
            let (base_x, base_y) = match req.corner {
                PopupCorner::BottomRight => (screen_w - CARD_W - margin - PAD, screen_h - CARD_H - margin - PAD),
                PopupCorner::TopRight => (screen_w - CARD_W - margin - PAD, margin - PAD),
                PopupCorner::TopLeft => (margin - PAD, margin - PAD),
                PopupCorner::BottomLeft => (margin - PAD, screen_h - CARD_H - margin - PAD),
            };

            let ex_style = WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TRANSPARENT
                | WS_EX_LAYERED;
            let title_w = wide("Gameshelf Achievement");
            let hwnd = CreateWindowExW(
                ex_style,
                cls_name.as_ptr(),
                title_w.as_ptr(),
                WS_POPUP,
                base_x,
                base_y,
                WIN_W,
                WIN_H,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if hwnd.is_null() {
                return;
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: WIN_W,
                    biHeight: -WIN_H, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed()],
            };

            let hdc_main = CreateCompatibleDC(null_mut());
            let mut main_bits: *mut std::ffi::c_void = null_mut();
            let hbmp_main: HBITMAP = CreateDIBSection(
                hdc_main,
                &bmi,
                DIB_RGB_COLORS,
                &mut main_bits,
                null_mut(),
                0,
            );
            let old_main = SelectObject(hdc_main, hbmp_main as HGDIOBJ);

            let hdc_scratch = CreateCompatibleDC(null_mut());
            let mut scratch_bits: *mut std::ffi::c_void = null_mut();
            let hbmp_scratch: HBITMAP = CreateDIBSection(
                hdc_scratch,
                &bmi,
                DIB_RGB_COLORS,
                &mut scratch_bits,
                null_mut(),
                0,
            );
            let old_scratch = SelectObject(hdc_scratch, hbmp_scratch as HGDIOBJ);

            let font_name = wide("Segoe UI");
            let f_eyebrow = CreateFontW(
                -11, 0, 0, 0, FW_BOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr(),
            );
            let f_title = CreateFontW(
                -15, 0, 0, 0, FW_SEMIBOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr(),
            );
            let f_desc = CreateFontW(
                -12, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr(),
            );
            let f_pill = CreateFontW(
                -10, 0, 0, 0, FW_BOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr(),
            );

            // Build straight-alpha static card RGBA/BGRA buffer once (customized A1-2)
            let total_bytes = (WIN_W * WIN_H * 4) as usize;
            let mut base_card = vec![0u8; total_bytes];
            let tier = rarity_tier(req.rarity_pct);
            let r_rgb = rarity_rgb(tier);

            // Card container: Night Purple #140f1e with subtle neutral #2e2644 1px border
            draw_rounded_box(
                &mut base_card,
                WIN_W,
                PAD as f32,
                PAD as f32,
                CARD_W as f32,
                CARD_H as f32,
                14.0,
                (20, 15, 30, 246),
                1.0,
                (46, 38, 68, 255),
            );

            // Icon tile (46x46) with rarity-colored 2px outline
            let ix = PAD + 14;
            let iy = PAD + 18;
            draw_rounded_box(
                &mut base_card,
                WIN_W,
                ix as f32,
                iy as f32,
                46.0,
                46.0,
                10.0,
                (28, 21, 44, 255),
                2.0,
                (r_rgb.0, r_rgb.1, r_rgb.2, 245),
            );

            if let Some((iw, ih, ref rgba)) = req.icon_rgba {
                let copy_w = iw.min(42) as i32;
                let copy_h = ih.min(42) as i32;
                for y in 0..copy_h {
                    for x in 0..copy_w {
                        let sidx = ((y as u32 * iw + x as u32) * 4) as usize;
                        if sidx + 3 < rgba.len() {
                            let dx = ix + 2 + x;
                            let dy = iy + 2 + y;
                            let didx = ((dy * WIN_W + dx) * 4) as usize;
                            blend_pixel(
                                &mut base_card,
                                didx,
                                rgba[sidx],
                                rgba[sidx + 1],
                                rgba[sidx + 2],
                                rgba[sidx + 3],
                            );
                        }
                    }
                }
            } else {
                draw_trophy_fallback(&mut base_card, WIN_W, ix + 2, iy + 2, r_rgb);
            }

            // Rarity pill on top-right
            let tier_name = rarity_label(tier, req.lang);
            let pill_text = match req.rarity_pct {
                Some(p) => format!("{tier_name} · {p:.1}%"),
                None => tier_name.to_string(),
            };
            let pill_w = if req.show_rarity {
                ((pill_text.chars().count() as f32) * 6.5 + 16.0).clamp(70.0, 148.0)
            } else {
                0.0
            };
            let pill_x = (PAD + CARD_W) as f32 - 14.0 - pill_w;
            let pill_y = (PAD + 14) as f32;
            if req.show_rarity {
                draw_rounded_box(
                    &mut base_card,
                    WIN_W,
                    pill_x,
                    pill_y,
                    pill_w,
                    19.0,
                    9.5,
                    (r_rgb.0, r_rgb.1, r_rgb.2, 40),
                    1.0,
                    (r_rgb.0, r_rgb.1, r_rgb.2, 165),
                );
            }

            // Bottom 3.5px theme-accent progress bar (NO numeric unlocked/total text!)
            if req.show_bar {
                let bar_x = (PAD + 14) as f32;
                let bar_y = (PAD + CARD_H - 9) as f32;
                let bar_w = (CARD_W - 28) as f32;
                draw_rounded_box(
                    &mut base_card,
                    WIN_W,
                    bar_x,
                    bar_y,
                    bar_w,
                    3.5,
                    1.75,
                    (37, 30, 56, 255),
                    0.0,
                    (0, 0, 0, 0),
                );
                let ratio = if req.total_count == 0 {
                    0.35
                } else {
                    (req.unlocked_count as f32 / req.total_count as f32).clamp(0.04, 1.0)
                };
                let fill_w = (bar_w * ratio).max(6.0);
                draw_rounded_box(
                    &mut base_card,
                    WIN_W,
                    bar_x,
                    bar_y,
                    fill_w,
                    3.5,
                    1.75,
                    (167, 139, 250, 255), // minimalistic theme accent #a78bfa
                    0.0,
                    (0, 0, 0, 0),
                );
            }

            // Text elements (only eyebrow + pill use rarity color)
            let eyebrow = if req.lang == Lang::It {
                format!("SBLOCCATO · {}", req.platform)
            } else {
                format!("UNLOCKED · {}", req.platform)
            };
            let text_x = ix + 46 + 12;
            let text_max_w = if req.show_rarity {
                (pill_x as i32 - text_x - 8).max(80)
            } else {
                CARD_W - (text_x - PAD) - 14
            };

            draw_text_onto_buf(
                hdc_scratch,
                scratch_bits as *mut u8,
                f_eyebrow,
                &eyebrow,
                &mut base_card,
                text_x,
                PAD + 14,
                text_max_w,
                16,
                r_rgb,
                DT_LEFT | DT_TOP | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            if req.show_rarity {
                draw_text_onto_buf(
                    hdc_scratch,
                    scratch_bits as *mut u8,
                    f_pill,
                    &pill_text,
                    &mut base_card,
                    pill_x.round() as i32,
                    pill_y.round() as i32,
                    pill_w.round() as i32,
                    19,
                    r_rgb,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
            draw_text_onto_buf(
                hdc_scratch,
                scratch_bits as *mut u8,
                f_title,
                &req.title,
                &mut base_card,
                text_x,
                if req.show_desc { PAD + 33 } else { PAD + 38 },
                CARD_W - (text_x - PAD) - 14,
                22,
                (244, 241, 251), // #f4f1fb
                DT_LEFT | DT_TOP | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            if req.show_desc {
                draw_text_onto_buf(
                    hdc_scratch,
                    scratch_bits as *mut u8,
                    f_desc,
                    &req.description,
                    &mut base_card,
                    text_x,
                    PAD + 55,
                    CARD_W - (text_x - PAD) - 14,
                    18,
                    (155, 146, 179), // #9b92b3
                    DT_LEFT | DT_TOP | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            // Precompute normalized distance from card perimeter for M3 rarity glow halo
            let mut halo_weights = vec![0.0f32; (WIN_W * WIN_H) as usize];
            for py in 0..WIN_H {
                for px in 0..WIN_W {
                    let d = sd_rounded_rect(
                        px as f32 + 0.5,
                        py as f32 + 0.5,
                        PAD as f32,
                        PAD as f32,
                        CARD_W as f32,
                        CARD_H as f32,
                        14.0,
                    );
                    if d > 0.0 && d < PAD as f32 {
                        let t = 1.0 - (d / PAD as f32);
                        halo_weights[(py * WIN_W + px) as usize] = t * t * 0.48;
                    }
                }
            }

            let start = Instant::now();
            let clamped_ms = req.duration_ms.clamp(2000, 10000);
            let total_dur = Duration::from_millis(clamped_ms);
            let total_secs = (clamped_ms as f32) / 1000.0;
            let fade_start = (total_secs - 0.55).max(0.5);
            let glow_mul = match req.glow {
                PopupGlowLevel::Off => 0.0,
                PopupGlowLevel::Standard => 1.0,
                PopupGlowLevel::Bright => 1.65,
            };
            let main_slice = std::slice::from_raw_parts_mut(main_bits as *mut u8, total_bytes);
            let mut msg: MSG = std::mem::zeroed();

            while start.elapsed() < total_dur {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let secs = start.elapsed().as_secs_f32();
                // M3 animation: drop 28px into corner with ease-out + rarity glow halo + clean fade
                let (alpha_norm, y_off, glow_strength) = if secs < 0.42 {
                    let t = (secs / 0.42).clamp(0.0, 1.0);
                    let ease = 1.0 - (1.0 - t).powi(3);
                    (ease, (-28.0 * (1.0 - ease)).round() as i32, ease * glow_mul)
                } else if secs < fade_start {
                    let pulse = 0.72 + 0.28 * ((secs - 0.42) * std::f32::consts::PI).sin().abs();
                    (1.0, 0, pulse * glow_mul)
                } else {
                    let t = ((secs - fade_start) / 0.55).clamp(0.0, 1.0);
                    let ease = 1.0 - t;
                    (ease, (-10.0 * t).round() as i32, ease * 0.5 * glow_mul)
                };

                // Write premultiplied BGRA pixels + M3 rarity halo into DIB
                for idx_px in 0..(WIN_W * WIN_H) as usize {
                    let i = idx_px * 4;
                    let src_a = base_card[i + 3] as f32 / 255.0;
                    if src_a > 0.01 {
                        let a = (src_a * alpha_norm).clamp(0.0, 1.0);
                        main_slice[i] = (base_card[i] as f32 * a).round() as u8;
                        main_slice[i + 1] = (base_card[i + 1] as f32 * a).round() as u8;
                        main_slice[i + 2] = (base_card[i + 2] as f32 * a).round() as u8;
                        main_slice[i + 3] = (a * 255.0).round() as u8;
                    } else {
                        let hw = halo_weights[idx_px] * glow_strength * alpha_norm;
                        if hw > 0.005 {
                            main_slice[i] = (r_rgb.2 as f32 * hw).round() as u8;
                            main_slice[i + 1] = (r_rgb.1 as f32 * hw).round() as u8;
                            main_slice[i + 2] = (r_rgb.0 as f32 * hw).round() as u8;
                            main_slice[i + 3] = (hw * 255.0).round() as u8;
                        } else {
                            main_slice[i] = 0;
                            main_slice[i + 1] = 0;
                            main_slice[i + 2] = 0;
                            main_slice[i + 3] = 0;
                        }
                    }
                }

                let dst_pt = POINT {
                    x: base_x,
                    y: base_y + y_off,
                };
                let src_pt = POINT { x: 0, y: 0 };
                let size = SIZE {
                    cx: WIN_W,
                    cy: WIN_H,
                };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    dst_pt.x,
                    dst_pt.y,
                    WIN_W,
                    WIN_H,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                UpdateLayeredWindow(
                    hwnd,
                    null_mut(),
                    &dst_pt,
                    &size,
                    hdc_main,
                    &src_pt,
                    0,
                    &blend,
                    ULW_ALPHA,
                );

                std::thread::sleep(Duration::from_millis(16));
            }

            SelectObject(hdc_scratch, old_scratch);
            DeleteObject(hbmp_scratch as HGDIOBJ);
            DeleteDC(hdc_scratch);

            SelectObject(hdc_main, old_main);
            DeleteObject(hbmp_main as HGDIOBJ);
            DeleteDC(hdc_main);

            DeleteObject(f_eyebrow as HGDIOBJ);
            DeleteObject(f_title as HGDIOBJ);
            DeleteObject(f_desc as HGDIOBJ);
            DeleteObject(f_pill as HGDIOBJ);

            DestroyWindow(hwnd);
        }
    }
}
