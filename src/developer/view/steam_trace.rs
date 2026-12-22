use super::super::trace::{self, Capture, Distribution, End, Mode};
use super::*;
use iced::widget::column;

fn ms(v: Option<u64>) -> String {
    v.map_or_else(|| "-".into(), |x| format!("{x} ms"))
}

fn values<'a>(name: &str, d: Distribution, goal: Option<u64>) -> El<'a> {
    let number = |x: u64| {
        if d.n == 0 {
            "-".to_owned()
        } else {
            x.to_string()
        }
    };
    let color = match goal {
        Some(limit) if d.n > 0 && d.p95 > limit => AMBER,
        _ => TEXT_PRIMARY,
    };
    row![
        container(line(name, TEXT_PRIMARY)).width(Length::FillPortion(3)),
        container(label(d.n.to_string())).width(Length::Fill),
        container(label(number(d.median))).width(Length::Fill),
        container(line(number(d.p95), color)).width(Length::Fill),
        container(label(number(d.max))).width(Length::Fill)
    ]
    .spacing(10)
    .into()
}

fn diagnosis(l: Lang, c: &Capture, metrics: &[Distribution; 4]) -> (&'static str, Color) {
    let [gaps, worker, view, total] = *metrics;
    if c.waiting() {
        return (
            t(
                l,
                "Start the download from the main window. This observer never starts a download.",
                "Avvia il download dalla finestra principale. Il monitor non avvia download.",
            ),
            LILAC,
        );
    }
    if gaps.n == 0 && c.end.is_some() {
        return (
            t(
                l,
                "No interval to measure. This observation ended without two distinct counters in one segment.",
                "Nessun intervallo da misurare. Osservazione terminata senza due valori diversi nello stesso segmento.",
            ),
            AMBER,
        );
    }
    if gaps.n == 0 {
        return (t(l,"Waiting for two distinct byte counters. Repeated values do not count as progress.","Servono due contatori di byte diversi. I valori ripetuti non indicano avanzamento."),AMBER);
    }
    if c.end.is_none() && c.age().is_some_and(|age| age > 3000) {
        return (
            t(
                l,
                "No fresh counter for over 3 seconds. Check Steam and the source events.",
                "Nessun nuovo dato da oltre 3 secondi. Controlla Steam e gli eventi di origine.",
            ),
            AMBER,
        );
    }
    if gaps.p95 > 1500 || c.gaps_over_three > 0 {
        return (t(l,"Slow counter updates. Check source events for stalls or a change to manifest data.","Aggiornamenti lenti. Cerca interruzioni o passaggi al manifest negli eventi di origine."),AMBER);
    }
    if total.n == 0 {
        return (
            t(
                l,
                "No paired view samples. Keep Downloads visible to measure card updates.",
                "Nessun campione abbinato alla vista. Tieni aperta la pagina Download.",
            ),
            AMBER,
        );
    }
    if total.p95 > 250 {
        if worker.n > 0 && worker.p95 > view.p95 {
            return (
                t(
                    l,
                    "Slow updates. The worker delivery stage has the higher p95.",
                    "Aggiornamenti lenti. Il p95 maggiore riguarda la consegna dei dati.",
                ),
                AMBER,
            );
        }
        return (t(l,"Card updates exceed 250 ms at p95. Check view events and page visibility.","Aggiornamenti oltre 250 ms al p95. Controlla gli eventi e la visibilità della pagina."),AMBER);
    }
    if c.longest < trace::WINDOW_MS {
        return (
            t(
                l,
                "Collect 120 seconds of progress in one segment before evaluating freshness.",
                "Raccogli 120 secondi di avanzamento nello stesso segmento prima della verifica.",
            ),
            LILAC,
        );
    }
    if total.n < c.samples() {
        return (t(l,"Some source samples have no matching card. Review the coverage before drawing conclusions.","Alcuni campioni non hanno una scheda associata. Verifica la copertura dei dati."),AMBER);
    }
    (t(l,"Recorded intervals meet both timing targets. Manual Windows checks remain separate.","Gli intervalli rispettano entrambi gli obiettivi. I test manuali Windows restano separati."),MINT_PROGRESS)
}

fn preview(app: &GameshelfApp, l: Lang) -> El<'static> {
    let mut body=column![
        heading(t(l,"Observe a Steam download","Osserva un download Steam")),
        line(t(l,"Read only. Use GameShelf to start or manage the download. No launcher commands are sent here.","Sola lettura. Avvia o gestisci il download da GameShelf. Qui non vengono inviati comandi."),TEXT_MUTED)
    ].spacing(10);
    if let Some((id, active)) = trace::target(app) {
        let game = app.current_game().unwrap();
        let size = if game.size_bytes > 0 {
            crate::i18n::format_size(game.size_bytes)
        } else {
            t(l, "unknown", "sconosciuto").to_owned()
        };
        let queue = app
            .active_downloads
            .iter()
            .filter(|d| d.provider == crate::provider_core::ProviderId::Steam)
            .count();
        body = body
            .push(line(
                format!(
                    "{}    /    App ID {id}    /    {} {size}    /    {} {queue}",
                    game.title,
                    t(l, "Disk estimate", "Spazio stimato"),
                    t(l, "Steam queue", "Coda Steam")
                ),
                TEXT_PRIMARY,
            ))
            .push(btn(
                if active {
                    t(l, "Observe active transfer", "Osserva trasferimento attivo")
                } else {
                    t(
                        l,
                        "Watch next download click",
                        "Osserva il prossimo clic su Scarica",
                    )
                },
                Action::Watch { app: id, active },
                true,
            ));
    } else {
        let text = if crate::net::offline() {
            t(
                l,
                "Offline mode. The recorded Reunion trace is available.",
                "Modalità offline. Puoi usare la traccia registrata di Reunion.",
            )
        } else if !app.config.steam.enabled
            || app
                .tools
                .health
                .iter()
                .any(|c| c.source == GameSource::Steam && c.found == Some(false))
        {
            t(
                l,
                "Steam is disabled or missing. Check Integrations.",
                "Steam disattivato o assente. Controlla Integrazioni.",
            )
        } else {
            t(
                l,
                "Select an uninstalled Steam game or a game with an active download on the shelf.",
                "Seleziona nello scaffale un gioco Steam da installare o con un download in corso.",
            )
        };
        body = body.push(line(text, AMBER));
    }
    panel(body)
}

pub(super) fn render(app: &GameshelfApp, l: Lang) -> El<'static> {
    let d = &app.tools;
    let replay = d.replay.is_some();
    let running = d.capture.as_ref().is_some_and(|c| c.end.is_none());
    let mut top = row![
        btn(
            t(l, "Live observation", "Osservazione dal vivo"),
            Action::ShowReplay(false),
            !replay
        ),
        btn(
            t(l, "Reunion replay", "Replay Reunion"),
            Action::ShowReplay(true),
            replay
        ),
        fill()
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if running {
        top = top.push(btn(
            t(l, "Stop observing", "Ferma monitoraggio"),
            Action::EndWatch,
            false,
        ));
    }
    let mut body = Column::new().spacing(12);
    if !running && !replay {
        body = body.push(preview(app, l));
    }
    if let Some(c) = d.trace_data() {
        if let Some(op) = c.op {
            top = top.push(btn(format!("Console  #{op}"), Action::Trace(op), false));
        }
        top = top.push(btn(
            t(l, "Save summary", "Salva riepilogo"),
            Action::SaveTrace,
            false,
        ));
        let state = match c.end {
            Some(End::Replay) => t(l, "REPLAY   /   Reunion M1", "REPLAY   /   Reunion M1"),
            Some(End::Capacity) => t(l, "Stopped at sample limit", "Limite campioni raggiunto"),
            Some(End::NextAttempt) => t(
                l,
                "Stopped at new operation",
                "Interrotto per nuova operazione",
            ),
            Some(End::User) => t(l, "Observation stopped", "Osservazione terminata"),
            None if c.waiting() => t(l, "Waiting for click", "In attesa del clic"),
            None => t(l, "Observing", "In osservazione"),
        };
        let title = if replay {
            state.to_owned()
        } else {
            format!("{state}    /    App ID {}", c.app)
        };
        let metrics = c.metrics();
        let (hint, color) = diagnosis(l, c, &metrics);
        let mut summary = column![
            row![
                heading(title),
                fill(),
                label(format!(
                    "{:.1} s    /    {} {}",
                    c.now as f64 / 1000.,
                    c.samples(),
                    t(l, "samples", "campioni")
                ))
            ]
            .align_y(Alignment::Center),
            line(hint, color),
            label(format!(
                "{} {}    /    {} {}    /    {} {}    /    {} {:.1} s    /    {} {}",
                t(l, "Fresh", "Nuovi"),
                c.fresh,
                t(l, "Repeated", "Ripetuti"),
                c.repeated,
                t(l, "Stale", "Obsoleti"),
                c.old,
                t(l, "Longest segment", "Segmento massimo"),
                c.longest as f64 / 1000.,
                t(l, "Gaps over 3 s", "Intervalli oltre 3 s"),
                c.gaps_over_three
            ))
        ]
        .spacing(10);
        if replay {
            summary = summary.push(line(
                t(
                    l,
                    "Recorded data only. Worker timing and focus were not recorded.",
                    "Solo dati registrati. Tempi di consegna e primo piano non disponibili.",
                ),
                LILAC,
            ));
        } else {
            summary = summary.push(label(format!(
                "{} {}    /    Manifest {}    /    {} {}",
                t(l, "Console", "Console"),
                c.console,
                c.manifest,
                t(l, "Last counter age", "Tempo dall'ultimo dato"),
                ms(c.age())
            )));
        }
        body = body.push(panel(summary));
        let [gap, worker, view, total] = metrics;
        body=body.push(panel(column![
            row![
                container(label(t(l,"STAGE   /   ms","FASE   /   ms"))).width(Length::FillPortion(3)),
                container(label("N")).width(Length::Fill),
                container(label(t(l,"Median","Mediana"))).width(Length::Fill),
                container(label("P95")).width(Length::Fill),
                container(label("Max")).width(Length::Fill)
            ].spacing(10),
            values(t(l,"Fresh counter interval","Intervallo dati nuovi"),gap,Some(1500)),
            values(t(l,"Source to worker delivery","Origine e consegna"),worker,None),
            values(t(l,"Delivery to card","Consegna e scheda"),view,None),
            values(t(l,"Source to card","Origine e scheda"),total,Some(250)),
            label(t(l,"Targets at p95 are 1,500 ms between updates and 250 ms to build a card. GPU presentation is excluded.","Obiettivi al p95 di 1.500 ms tra aggiornamenti e 250 ms fino alla scheda. Tempo GPU escluso."))
        ].spacing(11)));
        if !replay {
            let mut first = column![heading(t(
                l,
                "Dispatch and foreground changes",
                "Invio e primo piano"
            ))]
            .spacing(10);
            if c.mode == Mode::NextClick {
                first = first.push(line(
                    format!(
                        "{} {}    /    {} {}    /    {} {}",
                        t(l, "Install attempts", "Tentativi"),
                        c.dispatches,
                        t(l, "First dispatch", "Primo invio"),
                        ms(c.install),
                        t(l, "First nonzero counter", "Primo dato positivo"),
                        ms(c.first_progress)
                    ),
                    TEXT_PRIMARY,
                ));
            }
            if c.observer {
                for (name, f) in [
                    (t(l, "Steam foreground", "Steam in primo piano"), c.front),
                    (t(l, "Steam dialog", "Finestra Steam"), c.dialog),
                    (t(l, "Steam became visible", "Steam visibile"), c.visible),
                ] {
                    first = first.push(row![
                        line(name, TEXT_PRIMARY),
                        fill(),
                        label(format!(
                            "{}    /    {} {}",
                            f.count,
                            t(l, "First", "Prima volta"),
                            ms(f.first)
                        ))
                    ]);
                }
                first=first.push(label(t(l,"Window changes can be intentional. Check the console before attributing focus loss.","Un cambio di finestra può essere intenzionale. Verifica gli eventi nella console.")));
            } else {
                first = first.push(line(
                    t(
                        l,
                        "Foreground observation unavailable.",
                        "Monitoraggio primo piano non disponibile.",
                    ),
                    AMBER,
                ));
            }
            body = body.push(panel(first));
        }
    } else {
        body=body.push(panel(column![
            heading(t(l,"Explore a recorded download","Esplora un download registrato")),
            label(t(l,"119 samples from Life is Strange Reunion. Replay timing without downloading the game.","119 campioni di Life is Strange Reunion. Analizza i tempi senza scaricare il gioco.")),
            btn(t(l,"Open replay","Apri replay"),Action::ShowReplay(true),false)
        ].spacing(10)));
    }
    column![top, scrollable(body)].spacing(12).into()
}
