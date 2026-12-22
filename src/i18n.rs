use crate::model::{
    AccentPreset, AchFilter, AchSort, BackdropMode, ControllerBrand, CoverFraming, FilterMode,
    GameSource, HomeStyle, Lang, SortMode, ThemePreset,
};

pub struct Prompts {
    pub confirm: &'static str,
    pub back: &'static str,
    pub prev_tab: &'static str,
    pub next_tab: &'static str,
    pub view: &'static str,
    pub menu: &'static str,
    pub x_btn: &'static str,
    pub y_btn: &'static str,
    pub l3: &'static str,
    pub r3: &'static str,
    pub l3_r3: &'static str,
    pub downloads: &'static str,
}

pub fn prompts(brand: ControllerBrand) -> Prompts {
    prompts_for(brand, false)
}

pub fn prompts_for(brand: ControllerBrand, nintendo_swap_ab: bool) -> Prompts {
    match brand {
        ControllerBrand::PlayStation => Prompts {
            confirm: "✕",
            back: "○",
            prev_tab: "L1",
            next_tab: "R1",
            view: "Share",
            menu: "Options",
            x_btn: "□",
            y_btn: "△",
            l3: "L3",
            r3: "R3",
            l3_r3: "L3+R3",
            downloads: "L2",
        },
        ControllerBrand::Nintendo => Prompts {
            confirm: if nintendo_swap_ab { "A" } else { "B" },
            back: if nintendo_swap_ab { "B" } else { "A" },
            prev_tab: "L",
            next_tab: "R",
            view: "−",
            menu: "+",
            x_btn: "Y",
            y_btn: "X",
            l3: "LS",
            r3: "RS",
            l3_r3: "LS+RS",
            downloads: "ZL",
        },
        ControllerBrand::KeyboardMouse => Prompts {
            confirm: "Enter",
            back: "Esc",
            prev_tab: "Q",
            next_tab: "E",
            view: "Ctrl+F",
            menu: "Tab",
            x_btn: "X",
            y_btn: "Space",
            l3: "F2",
            r3: "F1",
            l3_r3: "L3+R3",
            downloads: "F3",
        },
        ControllerBrand::Xbox | ControllerBrand::Generic => Prompts {
            confirm: "A",
            back: "B",
            prev_tab: "LB",
            next_tab: "RB",
            view: "View",
            menu: "Menu",
            x_btn: "X",
            y_btn: "Y",
            l3: "L3",
            r3: "R3",
            l3_r3: "L3+R3",
            downloads: "LT",
        },
    }
}

pub fn t(lang: Lang, en: &'static str, it: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::It => it,
    }
}

pub fn source_label(lang: Lang, src: GameSource) -> &'static str {
    match src {
        GameSource::Steam => "Steam",
        GameSource::Epic => "Epic Games",
        GameSource::Gog => "GOG",
        GameSource::Ubisoft => "Ubisoft",
        GameSource::Ea => "EA App",
        GameSource::Xbox => "Xbox",
        GameSource::Minecraft => "Minecraft",
        GameSource::Rockstar => "Rockstar Games",
        GameSource::BattleNet => "Battle.net",
        GameSource::Riot => "Riot Client",
        GameSource::HoyoPlay => "HoYoPlay",
        GameSource::Itch => "itch.io",
        GameSource::Custom => t(lang, "Switch / Custom", "Switch / Personalizzato"),
        GameSource::Emulator => t(lang, "Emulator", "Emulatore"),
    }
}

pub fn accent_label(lang: Lang, a: AccentPreset) -> &'static str {
    match a {
        AccentPreset::Lavender => t(lang, "Lavender", "Lavanda"),
        AccentPreset::Violet => t(lang, "Deep Violet", "Viola intenso"),
        AccentPreset::Rose => t(lang, "Plum Rose", "Rosa prugna"),
        AccentPreset::Mint => t(lang, "Lilac Mint", "Menta lilla"),
    }
}

pub fn backdrop_label(lang: Lang, b: BackdropMode) -> &'static str {
    match b {
        BackdropMode::Game => t(lang, "Selected game", "Sfondo del gioco"),
        BackdropMode::Dark => t(lang, "Dimmed purple", "Viola scuro"),
        BackdropMode::Pure => t(lang, "Theme background", "Sfondo del tema"),
    }
}

pub fn theme_preset_label(lang: Lang, preset: ThemePreset) -> &'static str {
    match preset {
        ThemePreset::NightPurple => t(lang, "Night Purple", "Viola Notte"),
        ThemePreset::MidnightIndigo => t(lang, "Midnight Indigo", "Indaco Notte"),
        ThemePreset::ObsidianRose => t(lang, "Obsidian Rose", "Rosa Ossidiana"),
        ThemePreset::DeepEmerald => t(lang, "Deep Emerald", "Smeraldo Profondo"),
        ThemePreset::GraphiteGlass => t(lang, "Graphite Glass", "Vetro Grafite"),
    }
}

pub fn home_style_label(lang: Lang, h: HomeStyle) -> &'static str {
    match h {
        HomeStyle::Carousel => t(lang, "Recent carousel", "Carosello recenti"),
        HomeStyle::ContinueHero => t(lang, "Continue hero", "In evidenza"),
        HomeStyle::QuickPills => t(lang, "Carousel + filters", "Carosello + filtri"),
    }
}

pub fn sort_label(lang: Lang, s: SortMode) -> &'static str {
    match s {
        SortMode::Recent => t(lang, "Recently played", "Giocati di recente"),
        SortMode::Title => t(lang, "Title A–Z", "Titolo A–Z"),
        SortMode::Playtime => t(lang, "Most played", "Più giocati"),
        SortMode::Release => t(lang, "Release date", "Data di uscita"),
        SortMode::Custom => t(lang, "Default order", "Ordine predefinito"),
    }
}

pub fn filter_label(lang: Lang, f: FilterMode) -> &'static str {
    match f {
        FilterMode::All => t(lang, "All games", "Tutti i giochi"),
        FilterMode::Favorites => t(lang, "Favorites", "Preferiti"),
        FilterMode::Played => t(lang, "Played", "Giocati"),
        FilterMode::Unplayed => t(lang, "Never played", "Mai giocati"),
    }
}

pub fn ach_filter_label(lang: Lang, f: AchFilter) -> &'static str {
    match f {
        AchFilter::All => t(lang, "All", "Tutti"),
        AchFilter::Unlocked => t(lang, "Unlocked", "Sbloccati"),
        AchFilter::Locked => t(lang, "Locked", "Bloccati"),
    }
}

pub fn ach_sort_label(lang: Lang, s: AchSort) -> &'static str {
    match s {
        AchSort::UnlockedRarest => t(lang, "Unlocked · Rarest first", "Sbloccati · Dal più raro"),
        AchSort::Rarest => t(lang, "Rarest first", "Dal più raro"),
        AchSort::MostCommon => t(lang, "Most common", "Dal più comune"),
        AchSort::Name => t(lang, "Name A–Z", "Nome A–Z"),
    }
}

pub fn framing_label(lang: Lang, f: CoverFraming) -> &'static str {
    match f {
        CoverFraming::Cover => t(lang, "Fill cover", "Riempi scheda"),
        CoverFraming::Contain => t(lang, "Fit full art", "Mostra intera"),
        CoverFraming::Top => t(lang, "Focus top", "Allinea in alto"),
    }
}

pub fn format_playtime(lang: Lang, minutes: u64) -> String {
    if minutes == 0 {
        return t(lang, "0 min", "0 min").to_string();
    }
    let h = minutes / 60;
    let m = minutes % 60;
    if h == 0 {
        format!("{m} min")
    } else if m == 0 {
        format!("{h} h")
    } else {
        match lang {
            Lang::En => format!("{h} h {m} m"),
            Lang::It => format!("{h} h {m} min"),
        }
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return String::from("—");
    }
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        let mb = bytes as f64 / 1_048_576.0;
        format!("{mb:.0} MB")
    }
}

pub fn format_date(lang: Lang, iso: &str) -> String {
    let trimmed = iso.trim();
    if trimmed.is_empty() {
        return String::from("—");
    }
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() == 3 {
        if let (Ok(y), Ok(m), Ok(d)) = (
            parts[0].parse::<i32>(),
            parts[1].parse::<u32>(),
            parts[2].parse::<u32>(),
        ) {
            const EN_MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            const IT_MONTHS: [&str; 12] = [
                "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
            ];
            if (1..=12).contains(&m) {
                let idx = (m - 1) as usize;
                return match lang {
                    Lang::En => format!("{} {}, {}", EN_MONTHS[idx], d, y),
                    Lang::It => format!("{} {} {}", d, IT_MONTHS[idx], y),
                };
            }
        }
    }
    trimmed.to_string()
}

pub fn format_timestamp(lang: Lang, ts_secs: u64) -> String {
    if ts_secs == 0 {
        return t(lang, "Never", "Mai").to_string();
    }
    // Handle ms timestamps accidentally stored as > 10_000_000_000
    let secs = if ts_secs > 10_000_000_000 {
        (ts_secs / 1000) as i64
    } else {
        ts_secs as i64
    };
    if let Some(dt) = chrono::DateTime::from_timestamp(secs, 0) {
        let iso = dt.format("%Y-%m-%d").to_string();
        return format_date(lang, &iso);
    }
    t(lang, "Recently", "Di recente").to_string()
}

pub fn translate_genres(lang: Lang, raw: &str) -> String {
    if raw.trim().is_empty() {
        return String::from("—");
    }
    if lang == Lang::En {
        return raw
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    raw.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|g| match g.to_ascii_lowercase().as_str() {
            "action" => "Azione",
            "adventure" => "Avventura",
            "rpg" => "RPG",
            "indie" => "Indie",
            "simulation" => "Simulazione",
            "strategy" => "Strategia",
            "racing" => "Corse",
            "sports" => "Sport",
            "casual" => "Casual",
            "free to play" => "Free to Play",
            "early access" => "Accesso anticipato",
            "massively multiplayer" => "MMO",
            _ => g,
        })
        .collect::<Vec<_>>()
        .join(", ")
}
