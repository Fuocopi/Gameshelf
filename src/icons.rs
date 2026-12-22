use iced::widget::svg;

pub fn star_outline(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.2" stroke-linejoin="round"><path d="M12 3.02l2.92 5.91 6.53.95-4.72 4.6 1.11 6.5L12 17.9l-5.84 3.08 1.11-6.5-4.72-4.6 6.53-.95L12 3.02z"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn star_filled(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{hex}" stroke="{hex}" stroke-width="1.4" stroke-linejoin="round"><path d="M12 3.02l2.92 5.91 6.53.95-4.72 4.6 1.11 6.5L12 17.9l-5.84 3.08 1.11-6.5-4.72-4.6 6.53-.95L12 3.02z"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn lock_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#9e92aa" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="10" rx="2.5"/><path d="M8 11V7.5a4 4 0 0 1 8 0V11"/></svg>"##,
    )
}

pub fn unlock_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#a9dccc" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>"##,
    )
}

pub fn download_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#f5effa" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><path d="M7.5 11.5L12 16l4.5-4.5"/><path d="M5 19.5h14"/></svg>"##,
    )
}

pub fn search_icon() -> svg::Handle {
    search_icon_col("#e4d9ee")
}

pub fn search_icon_col(hex: &str) -> svg::Handle {
    svg::Handle::from_memory(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/></svg>"##,
    ).into_bytes())
}

pub fn view_toggle_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#dfd4ea" stroke-width="1.8" stroke-linejoin="round"><rect x="4" y="4" width="10" height="10" rx="2"/><rect x="10" y="10" width="10" height="10" rx="2" fill="#201b27"/></svg>"##,
    )
}

pub fn menu_lines_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#dfd4ea" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9.5" stroke-width="1.4" opacity="0.65"/><path d="M8 9h8M8 12h8M8 15h8"/></svg>"##,
    )
}

pub fn chevron_right() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#b9acc4" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>"##,
    )
}

pub fn chevron_down() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#e4d9ee" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>"##,
    )
}

pub fn chevron_up() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 15l6-6 6 6"/></svg>"##,
    )
}

pub fn gamepad_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.8" stroke-linejoin="round"><path d="M7.5 7h9a4.5 4.5 0 0 1 4.4 3.6l1 5.2a2.6 2.6 0 0 1-4.6 2.1L15.5 16h-7l-1.8 1.9a2.6 2.6 0 0 1-4.6-2.1l1-5.2A4.5 4.5 0 0 1 7.5 7z"/><path d="M8 10v3M6.5 11.5h3" stroke-linecap="round"/><circle cx="15.5" cy="10.8" r="1" fill="#d8bcf7"/><circle cx="17.2" cy="12.6" r="1" fill="#d8bcf7"/></svg>"##,
    )
}

pub fn wallpaper_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4.5" width="18" height="15" rx="3"/><circle cx="8.5" cy="9.5" r="1.5" fill="#a9dccc" stroke="none"/><path d="M21 15l-4.5-4.5-5.5 5.5-2.5-2.5L3 18.5"/></svg>"##,
    )
}

pub fn cover_frame_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="3" width="14" height="18" rx="3"/><path d="M9 8h6M9 12h6"/></svg>"##,
    )
}

pub fn rename_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 1 1 3 3L7 19l-4 1 1-4Z"/></svg>"##,
    )
}

pub fn folder_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6.5A2.5 2.5 0 0 1 5.5 4H10l2 2.5h6.5A2.5 2.5 0 0 1 21 9v8.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5Z"/></svg>"##,
    )
}

pub fn backup_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#a9dccc" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2Z"/><path d="M17 21v-8H7v8M7 3v5h8"/></svg>"##,
    )
}

pub fn visibility_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 12s3.5-6.5 9.5-6.5S21.5 12 21.5 12s-3.5 6.5-9.5 6.5S2.5 12 2.5 12Z"/><circle cx="12" cy="12" r="2.8"/></svg>"##,
    )
}

pub fn category_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d8bcf7" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="4" width="7" height="7" rx="1.8"/><rect x="13.5" y="4" width="7" height="7" rx="1.8"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.8"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.8"/></svg>"##,
    )
}

pub fn info_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 11v5"/><path d="M12 7.5h.01"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn trophy_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4h12v4a6 6 0 0 1-12 0V4Z"/><path d="M6 6H3.5v2a3 3 0 0 0 2.5 3"/><path d="M18 6h2.5v2a3 3 0 0 1-2.5 3"/><path d="M12 14v4"/><path d="M8 21h8"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn upload_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn settings_icon() -> svg::Handle {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#e4d9ee" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg>"##,
    )
}

pub fn warning_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><circle cx="12" cy="17" r="0.6" fill="{hex}"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn feedback_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8v.5z"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn arrow_up_right_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 17 17 7"/><path d="M7 7h10v10"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn eye_off_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9.9 4.2A10.4 10.4 0 0 1 12 4c6.4 0 10 8 10 8a17.7 17.7 0 0 1-3.1 4.4"/><path d="M6.6 6.6C4 8.4 2 12 2 12s3.6 8 10 8a9.8 9.8 0 0 0 4.6-1.1"/><line x1="2" y1="2" x2="22" y2="22"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn check_small_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn reset_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn close_x_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.6" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn crop_cover_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 22" fill="none"><rect x="1.5" y="1.5" width="15" height="19" rx="2.5" stroke="{hex}" stroke-width="1.8" fill="{hex}" fill-opacity="0.32"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn crop_top_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 22" fill="none"><rect x="1.5" y="1.5" width="15" height="19" rx="2.5" stroke="{hex}" stroke-width="1.8"/><path d="M2 3.5A2 2 0 0 1 4 2h10a2 2 0 0 1 2 1.5V12H2V3.5Z" fill="{hex}" fill-opacity="0.45"/><line x1="2" y1="12" x2="16" y2="12" stroke="{hex}" stroke-width="1.3" stroke-dasharray="2 2"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn crop_contain_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 22" fill="none"><rect x="1.5" y="1.5" width="15" height="19" rx="2.5" stroke="{hex}" stroke-width="1.8"/><rect x="4" y="5" width="10" height="12" rx="1.2" fill="{hex}" fill-opacity="0.38" stroke="{hex}" stroke-width="1.2"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn sliders_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round"><line x1="4" y1="7" x2="20" y2="7"/><circle cx="9" cy="7" r="2" fill="#1b1625"/><line x1="4" y1="12" x2="20" y2="12"/><circle cx="15" cy="12" r="2" fill="#1b1625"/><line x1="4" y1="17" x2="20" y2="17"/><circle cx="11" cy="17" r="2" fill="#1b1625"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn monitor_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="13" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn library_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 19V5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v14"/><path d="M4 16h16"/><line x1="9" y1="7" x2="9" y2="13"/><line x1="14" y1="7" x2="14" y2="13"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn clock_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15.5 14"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn fullscreen_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 9 4 4 9 4"/><polyline points="20 9 20 4 15 4"/><polyline points="4 15 4 20 9 20"/><polyline points="20 15 20 20 15 20"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn motion_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 5 15 12 5 19 5 5"/><line x1="19" y1="5" x2="19" y2="19"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn palette_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><circle cx="9" cy="10" r="1.2" fill="{hex}"/><circle cx="14.5" cy="9.5" r="1.2" fill="{hex}"/><circle cx="14.5" cy="14.5" r="1.2" fill="{hex}"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn resize_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 4 20 4 20 9"/><polyline points="9 20 4 20 4 15"/><line x1="20" y1="4" x2="13.5" y2="10.5"/><line x1="4" y1="20" x2="10.5" y2="13.5"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn corner_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M5 19V9a4 4 0 0 1 4-4h10"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn spacing_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="5" x2="4" y2="19"/><line x1="20" y1="5" x2="20" y2="19"/><line x1="8" y1="12" x2="16" y2="12"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn refresh_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn key_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="14" r="4"/><path d="M11 11l8.5-8.5"/><path d="M17 5l2.5 2.5"/><path d="M14.5 7.5l2 2"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn globe_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><line x1="3" y1="12" x2="21" y2="12"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn volume_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 3 9 3 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M18.5 6a8.5 8.5 0 0 1 0 12"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn moon_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5Z"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn layers_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 3 3 8 12 13 21 8 12 3"/><polyline points="3 12.5 12 17.5 21 12.5"/><polyline points="3 17 12 22 21 17"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn power_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn update_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><polyline points="7 10 12 15 17 10"/><path d="M5 17v2a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-2"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn pin_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 3h6l-1 6 3 3v2H7v-2l3-3-1-6z"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}

pub fn dlc_box_icon(hex: &str) -> svg::Handle {
    let xml = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.27 6.96 12 12.01 20.73 6.96"/><line x1="12" y1="22.08" x2="12" y2="12"/></svg>"##
    );
    svg::Handle::from_memory(xml.into_bytes())
}
