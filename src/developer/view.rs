use super::*;
mod steam_trace;
use crate::{i18n::t, model::Lang, theme::*};
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column, Row, Space},
    Alignment, Background, Border, Color, Element, Font, Length,
};
type El<'a> = Element<'a, Action>;
const LILAC: Color = Color::from_rgb(0.82, 0.72, 0.98);
const AMBER: Color = Color::from_rgb(1., 0.78, 0.45);
fn btn<'a>(label: impl Into<String>, action: Action, active: bool) -> El<'a> {
    button(text(label.into()).size(13).font(font_semibold()))
        .padding([8, 12])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if active {
                LILAC
            } else if status == button::Status::Hovered {
                CARD_HOVER
            } else {
                CARD_SURFACE
            })),
            text_color: if active { BG_NIGHT } else { TEXT_PRIMARY },
            border: Border {
                radius: 7.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(action)
        .into()
}
fn label<'a>(s: impl Into<String>) -> El<'a> {
    text(s.into())
        .font(font_semibold())
        .size(13)
        .color(TEXT_MUTED)
        .into()
}
fn heading<'a>(s: impl Into<String>) -> El<'a> {
    text(s.into())
        .font(font_semibold())
        .size(21)
        .color(TEXT_PRIMARY)
        .into()
}
fn panel<'a>(body: impl Into<El<'a>>) -> El<'a> {
    container(body)
        .style(|_| container::Style {
            background: Some(PANEL_DARK.into()),
            border: Border {
                radius: 12.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .padding(18)
        .width(Length::Fill)
        .into()
}
fn fill() -> Space {
    Space::with_width(Length::Fill)
}
fn line<'a>(s: impl Into<String>, color: Color) -> El<'a> {
    text(s.into()).size(14).color(color).into()
}
pub(super) fn render(app: &GameshelfApp) -> El<'_> {
    let d = &app.tools;
    let l = app.config.language;
    let mut bar = Row::new().spacing(6);
    for &p in PAGES {
        let name = match p {
            Page::Console => "Console",
            Page::Tests => t(l, "Test Explorer", "Test"),
            Page::Health => t(l, "Integrations", "Integrazioni"),
            Page::Network => t(l, "Network", "Rete"),
            Page::SteamTrace => t(l, "Steam trace", "Traccia Steam"),
            #[cfg(feature = "profiling")]
            Page::Performance => t(l, "Performance", "Prestazioni"),
            #[cfg(feature = "simulation")]
            Page::Simulation => t(l, "Simulation", "Simulazione"),
        };
        bar = bar.push(btn(name, Action::Page(p), d.page == p));
    }
    let body = match d.page {
        Page::Console | Page::Network => console(d, l),
        Page::Tests => tests(app, l),
        Page::SteamTrace => steam_trace::render(app, l),
        Page::Health => health_view(app, l),
        #[cfg(feature = "profiling")]
        Page::Performance => performance(app, l),
        #[cfg(feature = "simulation")]
        Page::Simulation => simulation(d, l),
    };
    let notice = if let Some((en, it)) = d.notice {
        t(l, en, it)
    } else if d.busy {
        t(l, "Running offline checks", "Test offline in corso")
    } else {
        t(l, "Local session", "Sessione locale")
    };
    let header = row![
        heading("Gameshelf"),
        text(t(l, "Developer Tools", "Strumenti sviluppatore"))
            .size(21)
            .color(LILAC),
        fill(),
        line(notice, MINT_PROGRESS),
        btn(t(l, "Close", "Chiudi"), Action::Close, false)
    ]
    .align_y(Alignment::Center)
    .spacing(10);
    container(
        column![
            header,
            bar,
            container(body).height(Length::Fill),
            row![
                label(cases::build()),
                fill(),
                label(t(
                    l,
                    "LB / RB   Switch tabs       Esc   Close",
                    "LB / RB   Cambia scheda       Esc   Chiudi"
                ))
            ]
        ]
        .spacing(15),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(BG_NIGHT.into()),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    })
    .into()
}

fn console(d: &Tools, l: Lang) -> El<'_> {
    let visible = d.visible();
    let selected = visible
        .iter()
        .filter(|e| d.selected.contains(&e.key))
        .count();
    let mut lines = Column::new().spacing(3);
    if visible.is_empty() {
        lines=lines.push(panel(column![heading(t(l,"No matching events","Nessun evento corrispondente")),label(t(l,"Open a download or replay a case in Test Explorer. Clear filters to see other events.","Apri un download o ripeti un test. Azzera i filtri per vedere gli altri eventi."))].spacing(9)));
    }
    for e in &visible {
        let chosen = d.selected.contains(&e.key);
        let color = match e.level {
            "ERROR" | "FAIL" => HELP_RED,
            "PASS" => MINT_PROGRESS,
            "WARN" => AMBER,
            _ => LILAC,
        };
        let prefix = format!(
            "{:>7}  {:<5} {:<5} #{:<5} {:<10}",
            e.ms,
            e.level,
            e.group,
            e.op,
            e.job.map_or_else(|| "-".into(), |j| j.to_string())
        );
        let body = row![
            text(prefix).size(12).font(Font::MONOSPACE).color(color),
            text(&e.text)
                .font(Font::MONOSPACE)
                .size(12)
                .color(TEXT_PRIMARY)
        ]
        .spacing(8);
        lines = lines.push(
            button(body)
                .width(Length::Fill)
                .padding([8, 9])
                .on_press(Action::Select(e.key))
                .style(move |_, s| button::Style {
                    background: Some(
                        if chosen {
                            CARD_HOVER
                        } else if s == button::Status::Hovered {
                            CARD_SURFACE
                        } else {
                            PANEL_DARK
                        }
                        .into(),
                    ),
                    border: Border {
                        radius: 4.into(),
                        width: if chosen { 1. } else { 0. },
                        color: LILAC,
                    },
                    ..Default::default()
                }),
        );
    }
    let controls = row![
        text_input(t(l, "Search events", "Cerca eventi"), &d.query)
            .on_input(Action::Query)
            .size(14)
            .padding(8),
        text_input("App ID", &d.job)
            .on_input(Action::Job)
            .size(14)
            .padding(8)
            .width(113),
        text_input(t(l, "Operation", "Operazione"), &d.op)
            .on_input(Action::Op)
            .size(14)
            .padding(8)
            .width(120),
        btn(t(l, "Clear filters", "Azzera filtri"), Action::Clear, false),
        btn(
            if d.paused {
                t(l, "Resume", "Riprendi")
            } else {
                t(l, "Pause", "Pausa")
            },
            Action::Pause,
            d.paused
        ),
        btn(t(l, "Copy", "Copia"), Action::Copy, false),
        btn(t(l, "Save as", "Salva con nome"), Action::Export, false)
    ]
    .spacing(7)
    .align_y(Alignment::Center);
    let note = if d.page == Page::Network {
        t(l,"Only requests through Gameshelf HTTP. Store client traffic is outside this view. Bytes count the body read by Gameshelf.","Solo richieste HTTP di Gameshelf. Traffico dei launcher escluso. I byte indicano i dati letti da Gameshelf.")
    } else {
        t(l,"Read-only events. Times are milliseconds since opening. Select rows to copy or save, or leave all unselected for the filtered list.","Eventi in sola lettura. Tempi in millisecondi dall'apertura. Seleziona le righe o lascia la selezione vuota per usare tutti i risultati.")
    };
    column![
        label(note),
        controls,
        row![
            label(t(
                l,
                "TIME      LEVEL      SOURCE      OP      JOB           EVENT  /  EVIDENCE",
                "TEMPO      LIVELLO      FONTE      OP      ID           EVENTO  /  DATI"
            )),
            fill(),
            label(format!(
                "{} {}   /   {} {}",
                visible.len(),
                t(l, "events", "eventi"),
                selected,
                t(l, "selected", "selezionati")
            ))
        ],
        scrollable(lines).height(Length::Fill)
    ]
    .spacing(12)
    .into()
}

fn status<'a>(d: &Tools, id: &str, l: Lang) -> El<'a> {
    let (name, color) = match d.history.iter().rev().find(|r| r.case == id) {
        Some(r) if !d.current(r) => (t(l, "Stale", "Obsoleto"), AMBER),
        Some(r) if r.passed => (t(l, "Passed", "Superato"), MINT_PROGRESS),
        Some(r) => return btn(t(l, "Failed", "Fallito"), Action::Trace(r.op), false),
        None => (t(l, "Not run", "Da eseguire"), TEXT_MUTED),
    };
    line(name, color)
}
fn case_text(i: usize, l: Lang) -> (&'static str, &'static str) {
    if l == Lang::En {
        return (cases::CASES[i].2, cases::CASES[i].3);
    }
    [
        ("Richiesta", "Una sola richiesta dopo due clic e un timeout"),
        ("Ordine campioni", "4 MiB/s senza picchi anomali"),
        (
            "Aggiornamento",
            "Azzera la velocita in 3 s e riprendi dopo due campioni",
        ),
        (
            "Nuovo tentativo",
            "Ignora il completamento del tentativo precedente",
        ),
        ("Verifica", "Un solo completamento dopo la conferma"),
        ("Pausa", "Solo comando esplicito su tutta la coda Steam"),
        (
            "Formato errato",
            "Mantieni i contatori Steam mentre il secondo download avanza",
        ),
        (
            "Riavvio",
            "Ripristina una sola attivita senza inviare altre richieste",
        ),
        (
            "Launcher",
            "Rifiuta voci non valide e rispetta la cancellazione",
        ),
        ("Cache offline", "Crea scaffali senza servizi online"),
        ("Privacy", "Escludi dati privati e URL con credenziali"),
        (
            "Installazione",
            "Rifiuta i metadati non attendibili prima di eseguire il file",
        ),
        (
            "Primo clic",
            "Cinque avvii a caldo e due a freddo senza perdita di focus",
        ),
        (
            "Frequenza",
            "120 secondi su un titolo da 20-40 GB, p95 entro 1,5 s",
        ),
        (
            "Rimozione",
            "Controlla destinazione, avvio e rimozione confermata",
        ),
        (
            "Risorse",
            "Dieci cicli di libreria, avvio e riduzione a icona",
        ),
    ][i]
}
fn case_status<'a>(app: &GameshelfApp, i: usize, id: &str, l: Lang) -> El<'a> {
    if app.tools.skipped.contains(&i) {
        return line(t(l, "Skipped", "Saltato"), TEXT_MUTED);
    }
    if (cases::OFFLINE..cases::LIVE - 1).contains(&i)
        && (crate::net::offline()
            || !app
                .current_game()
                .is_some_and(|g| g.source == GameSource::Steam))
    {
        return line(t(l, "Blocked", "Bloccato"), AMBER);
    }
    status(&app.tools, id, l)
}
fn tests(app: &GameshelfApp, l: Lang) -> El<'_> {
    let d = &app.tools;
    let mut list = Column::new().spacing(5);
    for (i, &(id, provider, _, _)) in cases::CASES.iter().enumerate() {
        if matches!(i, 0 | 8 | 10 | 12) {
            list = list.push(label(match i {
                0 => t(l, "STEAM / TRANSFERS", "STEAM / TRASFERIMENTI"),
                8 => t(l, "LOCAL LIBRARY", "LIBRERIA LOCALE"),
                10 => t(l, "SECURITY", "SICUREZZA"),
                _ => t(l, "WINDOWS / MANUAL", "WINDOWS / MANUALE"),
            }));
        }
        let name = if i == 6 { provider } else { case_text(i, l).0 };
        list = list.push(
            row![
                btn(format!("{id}    {name}"), Action::Pick(i), d.case == i),
                fill(),
                case_status(app, i, id, l)
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
    }
    let idx = d.case;
    let replay = idx == cases::LIVE;
    let (id, provider, title, expect) = if replay {
        (
            cases::REUNION,
            "Steam",
            "Reunion",
            t(
                l,
                "Correct all three false speed drops with the monotonic sample clock.",
                "Correggi i tre cali di velocita usando il tempo monotono dei campioni.",
            ),
        )
    } else {
        let (name, expected) = case_text(idx, l);
        (cases::CASES[idx].0, cases::CASES[idx].1, name, expected)
    };
    let mut details = column![
        row![
            label(format!("{provider}  /  {id}")),
            fill(),
            case_status(app, idx, id, l)
        ],
        heading(title),
        label(t(l, "EXPECTED", "RISULTATO ATTESO")),
        line(expect, TEXT_PRIMARY)
    ]
    .spacing(11);
    if idx < cases::OFFLINE {
        details = details.push(btn(
            t(l, "Run selected", "Esegui test"),
            Action::Execute(Plan::One(idx)),
            true,
        ));
    } else if replay {
        details=details.push(line(t(l,"The recorded version used whole seconds. Replay its failing values, then compare the current meter.","La versione registrata usava secondi interi. Riproduci il problema e confronta il calcolo attuale."),TEXT_MUTED))
        .push(row![btn(t(l,"Replay failure","Riproduci errore"),Action::Execute(Plan::Legacy),false),
            btn(t(l,"Run current code","Verifica correzione"),Action::Execute(Plan::Corrected),true)].spacing(8));
    } else {
        let target = app.current_game().filter(|g| g.source == GameSource::Steam);
        let title = target.map(|g| g.title.as_str()).unwrap_or_else(|| {
            t(
                l,
                "Select a Steam game on the shelf",
                "Seleziona un gioco Steam nello scaffale",
            )
        });
        let size = target
            .filter(|g| g.size_bytes > 0)
            .map(|g| crate::i18n::format_size(g.size_bytes))
            .unwrap_or_else(|| t(l, "unknown", "sconosciuto").to_owned());
        let queue = app
            .active_downloads
            .iter()
            .filter(|j| j.provider == crate::provider_core::ProviderId::Steam)
            .count();
        details=details.push(line(t(l,"Manual only. No live command is sent here.","Solo manuale. Nessun comando reale viene inviato."),AMBER))
            .push(line(format!("{title}   /   {} {size}   /   {} {queue}",t(l,"Disk estimate","Spazio stimato"),t(l,"Steam queue","Coda Steam")),TEXT_PRIMARY))
            .push(label(t(l,"Use the library after checking the title, disk space and queue. Check the console during the manual trial.","Verifica titolo, spazio e coda prima di usare la libreria. Controlla la console durante la prova.")));
    }
    if replay {
        details = details.push(btn(
            t(
                l,
                "Review the 119 recorded samples",
                "Esamina i 119 campioni registrati",
            ),
            Action::ShowReplay(true),
            false,
        ));
    } else if (cases::OFFLINE..cases::OFFLINE + 2).contains(&idx) {
        details = details.push(btn(
            t(l, "Preview Steam trace", "Anteprima traccia Steam"),
            Action::ShowReplay(false),
            false,
        ));
    }
    if (cases::OFFLINE..cases::LIVE).contains(&idx) {
        details = details.push(btn(
            if d.skipped.contains(&idx) {
                t(l, "Restore case", "Ripristina test")
            } else {
                t(l, "Skip manual case", "Salta test manuale")
            },
            Action::Skip(idx),
            false,
        ));
    }
    for (i, r) in d
        .history
        .iter()
        .rev()
        .filter(|r| r.case == id)
        .take(2)
        .enumerate()
    {
        let text = if i == 0 {
            t(l, "ACTUAL", "RISULTATO")
        } else if r.client == d.client() {
            t(l, "PREVIOUS", "PRECEDENTE")
        } else {
            t(l, "DIFFERENT CLIENT", "CLIENT DIVERSO")
        };
        details = details
            .push(label(format!("{text}   /   {}   /   {} ms", r.at, r.ms)))
            .push(line(
                &r.actual,
                if r.passed { MINT_PROGRESS } else { HELP_RED },
            ))
            .push(label(format!("{}    Steam {}", r.build, r.client)))
            .push(btn(
                format!("{}  #{}", t(l, "Inspect events", "Vedi eventi"), r.op),
                Action::Trace(r.op),
                !r.passed,
            ))
    }
    let actions = row![
        btn(
            t(l, "Run all offline", "Esegui tutti offline"),
            Action::Execute(Plan::All),
            true
        ),
        btn(
            t(l, "Rerun failures", "Ripeti test falliti"),
            Action::Execute(Plan::Failed),
            false
        ),
        fill(),
        btn("M1    Reunion", Action::Pick(cases::LIVE), replay)
    ]
    .spacing(8);
    column![
        actions,
        row![
            container(scrollable(list)).width(346),
            container(scrollable(panel(details))).width(Length::Fill)
        ]
        .spacing(17)
        .height(Length::Fill)
    ]
    .spacing(14)
    .into()
}

fn health_view(app: &GameshelfApp, l: Lang) -> El<'_> {
    let d = &app.tools;
    let mut items = Column::new().spacing(8);
    for check in &d.health {
        let p = check.provider();
        let local = app
            .games
            .iter()
            .filter(|g| g.source == check.source && g.installed)
            .count();
        let active = || app.active_downloads.iter().filter(|g| g.provider == p);
        let states = check.states(
            local,
            active().any(|g| g.live_at.is_some() && g.stale_secs < 3),
            active().any(|g| g.speed_bps.is_some()),
        );
        let names = if l == Lang::En {
            [
                "Detection",
                "Launch",
                "Install",
                "Progress",
                "Speed",
                "Pause",
                "Remove",
                "Update",
            ]
        } else {
            [
                "Rilevamento",
                "Avvio",
                "Installa",
                "Progresso",
                "Velocita",
                "Pausa",
                "Rimuovi",
                "Aggiorna",
            ]
        };
        let mut badges = Row::new().spacing(5);
        for (i, state) in states.iter().enumerate() {
            use health::State::*;
            let (s, c) = match state {
                Available => (t(l, "Available", "Disponibile"), MINT_PROGRESS),
                Limited if i == 5 => (t(l, "All jobs", "Intera coda"), AMBER),
                Limited => (t(l, "Limited", "Limitato"), AMBER),
                Unavailable => (t(l, "Unavailable", "Assente"), TEXT_MUTED),
                Unknown => (t(l, "Unknown", "Ignoto"), TEXT_MUTED),
                Untested => (t(l, "Untested", "Da provare"), LILAC),
            };
            badges = badges.push(
                column![label(names[i]), line(s, c)]
                    .width(Length::Fill)
                    .spacing(3),
            )
        }
        let reason = if !check.enabled {
            t(l, "Disabled in Settings", "Disattivato nelle impostazioni")
        } else if crate::net::offline() {
            t(l, "Offline policy", "Modalita offline")
        } else if check.found == Some(false) {
            t(l, "Launcher not detected", "Launcher non rilevato")
        } else if check.source == GameSource::Steam {
            if check.connected {
                t(
                    l,
                    "Connected. Queue-wide controls.",
                    "Connesso. Comandi per tutta la coda.",
                )
            } else {
                t(
                    l,
                    "No signed-in desktop detected",
                    "Sessione desktop non rilevata",
                )
            }
        } else if check.found == Some(true) {
            t(l, "Continue in the launcher", "Continua nel launcher")
        } else {
            t(l, "Local evidence only", "Solo verifiche locali")
        };
        items = items.push(panel(
            column![
                row![
                    heading(p.label()),
                    label(format!(
                        "Build {}    /    {local} {}",
                        check.version,
                        t(l, "installed", "installati")
                    )),
                    fill(),
                    label(reason)
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                badges
            ]
            .spacing(10),
        ));
    }
    column![row![heading(t(l,"Local checks","Verifiche locali")),label(&d.checked_at),fill(),
        btn(if d.checking{t(l,"Checking","Verifica")}else{t(l,"Refresh","Aggiorna")},Action::Inspect,true)].spacing(12).align_y(Alignment::Center),
        label(t(l,"Read-only detection. ? means the client build is unknown. A launch is never attempted here.","Rilevamento in sola lettura. ? indica una versione sconosciuta. Questa pagina non avvia giochi.")),
        scrollable(items).height(Length::Fill)].spacing(12).into()
}

#[cfg(feature = "profiling")]
fn performance(app: &GameshelfApp, l: Lang) -> El<'_> {
    let Some(p) = &app.tools.perf else {
        return label("...");
    };
    let unknown = t(l, "Unavailable", "Non disponibile");
    let metric =
        |name: &str, value: String| panel(column![label(name), heading(value)].spacing(10));
    let handles = app.cover_handles.len()
        + app.ach_icons.len()
        + [
            app.backdrop.is_some(),
            app.prev_backdrop.is_some(),
            app.hero_banner.is_some(),
            app.studio_preview_backdrop.is_some(),
        ]
        .into_iter()
        .filter(|v| *v)
        .count();
    let tasks = app.loading_covers.len() + app.loading_ach_icons.len();
    let mut icons = [0usize; 3];
    if let (Some((game, _)), Some(summary)) = (&app.achievement_source, &app.active_achievements) {
        for achievement in &summary.items {
            let key = crate::achievement_icons::key(game, achievement);
            let slot = if app.ach_icons.contains_key(&key) {
                0
            } else if app.loading_ach_icons.contains(&key) {
                1
            } else {
                2
            };
            icons[slot] += 1;
        }
    }
    let cards=column![
        heading(t(l,"Process sample","Campione processo")),
        label(t(l,"One sample per second while this tab is open. Frame intervals measure redraw events, not GPU render time.","Un campione al secondo solo con questa scheda aperta. Gli intervalli indicano il ridisegno, non il tempo GPU.")),
        row![metric("CPU",p.cpu.map_or_else(||"...".into(),|x|format!("{x:.2}%"))),metric(t(l,"Working set","Memoria residente"),p.rss.map_or_else(||unknown.into(),|n|format!("{:.1} MiB",n as f64/1048576.))),metric(t(l,"Busiest GPU engine","Motore GPU piu attivo"),p.engine.map_or_else(||unknown.into(),|n|format!("{n:.1}%"))),metric(t(l,"Dedicated GPU memory","Memoria GPU dedicata"),p.dedicated.map_or_else(||unknown.into(),|n|format!("{:.1} MiB",n as f64/1048576.)))].spacing(11),
        row![metric(t(l,"Main window redraws","Ridisegni finestra principale"),p.redraws.to_string()),metric(t(l,"Mean interval","Intervallo medio"),p.interval.map_or_else(||"-".into(),|n|format!("{n:.2} ms"))),metric(t(l,"Image handles","Immagini in memoria"),handles.to_string())].spacing(11),
        row![metric(t(l,"Steam scan workers","Scansioni Steam"),usize::from(app.downloads.scanning).to_string()),metric(t(l,"Image requests in flight","Richieste immagini attive"),tasks.to_string()),metric(t(l,"Active jobs","Attivita"),app.active_downloads.len().to_string())].spacing(11),
        heading(t(l,"Achievement icons for the selected game","Icone obiettivi del gioco selezionato")),
        label(t(l,"Open Details or Now Playing to load the icons.","Apri Dettagli o In gioco per caricare le icone.")),
        row![
            metric(t(l,"Ready","Caricate"), icons[0].to_string()),
            metric(t(l,"Pending","In attesa"), icons[1].to_string()),
            metric(t(l,"Missing or not requested","Mancanti o non richieste"), icons[2].to_string())
        ].spacing(11)
    ].spacing(13);
    scrollable(cards).into()
}
#[cfg(feature = "simulation")]
fn simulation(d: &Tools, l: Lang) -> El<'_> {
    let warning=line(t(l,"SIMULATION   /   Isolated in memory. No real files, network requests or launcher commands.","SIMULAZIONE   /   Isolata in memoria. Nessun file reale, richiesta di rete o comando ai launcher."),AMBER);
    let mut list = Column::new().spacing(10);
    for (i, (id, name)) in cases::SIM.iter().enumerate() {
        let mut details = column![row![
            btn(
                t(
                    l,
                    name,
                    [
                        "10.000 giochi",
                        "Trasferimento da 150 GB",
                        "Blocco di 79 s",
                        "Cambio formato",
                        "Spazio esaurito",
                        "Modalita offline",
                        "Riavvio launcher"
                    ][i]
                ),
                Action::Execute(Plan::Simulation(i)),
                false
            ),
            fill(),
            status(d, id, l)
        ]
        .align_y(Alignment::Center)]
        .spacing(7);
        if let Some(run) = d.history.iter().rev().find(|r| &r.case == id) {
            details = details.push(
                row![
                    label(format!("{}    {} ms", run.actual, run.ms)),
                    fill(),
                    btn(format!("#{}", run.op), Action::Trace(run.op), false)
                ]
                .align_y(Alignment::Center),
            )
        }
        list = list.push(panel(details));
    }
    let banner = list;
    column![
        heading(t(l, "Simulation", "Simulazione")),
        warning,
        scrollable(banner).height(Length::Fill)
    ]
    .spacing(12)
    .into()
}
