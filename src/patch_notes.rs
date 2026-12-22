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

const V_0_1_0_ALPHA_6_ENTRIES: &[PatchNoteEntry] = &[
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "Steam Desktop Downloads, Epic Games & Header Queue Control",
        title_it: "Download Steam desktop, Epic Games e controllo coda in alto",
        detail_en: "Track Steam desktop installs live with single-phase status (Downloading or Unpacking), Epic Games Windows handoffs & detection, and one clean Pause/Resume Steam Queue control in the Downloads header.",
        detail_it: "Segui i download di Steam in tempo reale con una sola fase chiara (Download o Decompressione), integrazione Epic Games su Windows e un unico pulsante Sospendi/Riprendi Coda Steam nell'intestazione.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::New,
        title_en: "Collapsible DLC Drawer & Multi-Disc Emulator Grouping",
        title_it: "Cassetto DLC espandibile e raggruppamento giochi multi-disco",
        detail_en: "Details > Info now displays DLCs in a sleek collapsible drawer with status checkmarks and an Open Steam DLC Manager shortcut. Multi-disc emulator ROMs group cleanly under a single game entry.",
        detail_it: "Dettagli > Info mostra ora i DLC in un pannello apribile con spunte di stato e collegamento diretto alla gestione DLC su Steam. Le ROM multi-disco degli emulatori vengono raggruppate ordinatamente.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::Improved,
        title_en: "One-Press Developer Mode & Prebuilt Developer Edition",
        title_it: "Modalità Sviluppatore immediata ed edizione Developer pronta",
        detail_en: "Gameshelf-Developer.exe is now published alongside Gameshelf.exe on GitHub Releases. Press Ctrl+Shift+D anytime (or click OPEN in Settings > Advanced) with no compiling needed; --developer enables it at startup.",
        detail_it: "Gameshelf-Developer.exe è ora pubblicato insieme a Gameshelf.exe su GitHub Releases. Premi Ctrl+Maiusc+D in qualsiasi momento (o APRI in Impostazioni > Avanzate) senza compilare nulla; --developer la attiva all'avvio.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::Fix,
        title_en: "Animated Storage Bar, Button Alignment & Clean Cover Edges",
        title_it: "Barra spazio disco animata, allineamento pulsanti e copertine pulite",
        detail_en: "Fixed degenerate zero-radius rounded bar clipping in Install Confirm, unified optical alignment across controller prompts and buttons, and eliminated dark shadow/corner artifacts around covers.",
        detail_it: "Corretto il taglio grafico della barra di installazione, uniformato l'allineamento di icone controller e pulsanti in tutta l'app ed eliminati gli artefatti agli angoli e alle ombre delle copertine.",
    },
    PatchNoteEntry {
        kind: PatchBadgeKind::Improved,
        title_en: "Offline Mode, DPAPI Protection, Idle CPU & Achievement Icons",
        title_it: "Modalità offline, protezione DPAPI, CPU a riposo e icone obiettivi",
        detail_en: "Added --offline / Gameshelf.offline support, Windows DPAPI protection for saved credentials, dramatically lower idle CPU usage, and unified achievement icon caching.",
        detail_it: "Aggiunti modalità offline (--offline / Gameshelf.offline), protezione DPAPI per i dati salvati, netto calo dell'uso CPU a riposo e cache unificata delle icone obiettivi.",
    },
];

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
        version: "0.1.0-alpha.6",
        date: "2026-12-22",
        headline_en: "Steam & Epic Downloads, DLC Drawer, Clean UI Polish & Easy Developer Mode",
        headline_it: "Download Steam ed Epic, pannello DLC, rifinitura UI e Modalità Sviluppatore immediata",
        entries: V_0_1_0_ALPHA_6_ENTRIES,
    },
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
