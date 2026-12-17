use crate::model::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchBadgeKind {
    New,
    Improved,
    Fix,
    Wip,
}

impl PatchBadgeKind {
    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::New, Lang::En) => "NEW",
            (Self::New, Lang::It) => "NOVITA",
            (Self::Improved, Lang::En) => "IMPROVED",
            (Self::Improved, Lang::It) => "MIGLIORATO",
            (Self::Fix, Lang::En) => "FIX",
            (Self::Fix, Lang::It) => "RISOLTO",
            (Self::Wip, _) => "WIP",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PatchNoteEntry {
    pub kind: PatchBadgeKind,
    pub title_en: &'static str,
    pub title_it: &'static str,
    pub detail_en: &'static str,
    pub detail_it: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct PatchNoteRelease {
    pub version: &'static str,
    pub date: &'static str,
    pub headline_en: &'static str,
    pub headline_it: &'static str,
    pub entries: &'static [PatchNoteEntry],
}

const V_0_1_0_ALPHA_5_ENTRIES: &[PatchNoteEntry] = &[
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "Switch Library Opaque Intro & Patch Notes Timeline",
        title_it: "Schermata iniziale Switch Library opaca e Note di rilascio",
        detail_en: "Added the full-opaque Switch Library startup reveal (shielding cover loading underneath) and this structured Patch Notes window after updates or via Settings > Setup & Data.",
        detail_it: "Aggiunta la schermata iniziale opaca in stile Switch Library (che nasconde il caricamento delle copertine) e questa finestra Note di rilascio dopo gli aggiornamenti o da Impostazioni > Configurazione e Dati.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "Persistent Owned Library & Missing-Launcher Prompt",
        title_it: "Libreria completa persistente e richiesta launcher mancante",
        detail_en: "Games installed once remain in your library even after uninstalling (with custom covers and categories intact). Requesting a download when its store client is missing offers to install the client and queue the game.",
        detail_it: "I giochi installati almeno una volta restano in libreria anche dopo la disinstallazione (mantenendo copertine e categorie). Scaricando un titolo senza il suo launcher verrai guidato a installare prima il client.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "Dedicated Settings > Achievements & UI Sound Packs",
        title_it: "Sezione Impostazioni > Obiettivi e Pacchetti Sonori UI",
        detail_en: "Moved all achievement popup duration, rarity glow, sound, pinned limits and account sync controls into Settings > Achievements, plus 4 selectable sound packs (Aero, Console, Minimal, Retro).",
        detail_it: "Tutte le opzioni per durata, bagliore rarita, audio, obiettivi fissati e account sono ora in Impostazioni > Obiettivi, insieme a 4 pacchetti sonori (Aero, Console, Minimal, Retro).",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::Improved,
        title_en: "Default Startup Shelf, Auto-Scan Schedule & Live Non-Steam Sync",
        title_it: "Scaffale iniziale, scansione programmata e obiettivi live",
        detail_en: "Pick which shelf opens on startup, schedule automatic background library scans, and poll RetroAchievements / GOG / Xbox progress live while playing.",
        detail_it: "Scegli lo scaffale di avvio, pianifica la scansione automatica periodica e aggiorna dal vivo obiettivi RetroAchievements, GOG e Xbox mentre giochi.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::Fix,
        title_en: "App-Wide Button Alignment & Clock / Footer Symmetry",
        title_it: "Allineamento pulsanti, orologio e barre in tutta l'app",
        detail_en: "Fixed Settings footer offset, stacked dense segmented controls, centered topbar layers onto 48 px row height, and unified dialog button sizing.",
        detail_it: "Corretto il rientro del footer nelle Impostazioni, impilati i selettori larghi, allineati i livelli della barra superiore su 48 px e uniformati i pulsanti delle finestre.",
    },
];

const V_0_1_0_ALPHA_4_ENTRIES: &[PatchNoteEntry] = &[
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "GitHub Auto-Updater & In-App Feedback Manager",
        title_it: "Aggiornamenti automatici GitHub e Gestione Feedback",
        detail_en: "Automatic update checks against GitHub Releases plus an interactive feedback inbox and issue composer inside Settings.",
        detail_it: "Controllo automatico degli aggiornamenti su GitHub Releases e gestione dei feedback direttamente dalle Impostazioni.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "Controller Auto-Recognition & Windows App Icon",
        title_it: "Riconoscimento controller automatico e icona applicazione",
        detail_en: "Dynamic PlayStation, Xbox and Nintendo glyph switching alongside an embedded Windows executable icon and Exit/Minimize menu.",
        detail_it: "Icone dinamiche PlayStation, Xbox e Nintendo, icona eseguibile Windows integrata e finestra Esci / Riduci a icona.",
    },
];

pub const PATCH_RELEASES: &[PatchNoteRelease] = &[
    PatchNoteRelease {
        version: "0.1.0-alpha.5",
        date: "2026-12-17",
        headline_en: "Full Owned Library, Switch Startup Curtain & Achievements Hub",
        headline_it: "Libreria completa persistente, avvio Switch Library e Centro Obiettivi",
        entries: V_0_1_0_ALPHA_5_ENTRIES,
    },
    PatchNoteRelease {
        version: "0.1.0-alpha.4",
        date: "2026-12-16",
        headline_en: "GitHub Auto-Updater, Feedback Hub & Multi-Controller Prompts",
        headline_it: "Aggiornamenti GitHub, Gestione Feedback e icone controller dinamiche",
        entries: V_0_1_0_ALPHA_4_ENTRIES,
    },
];
