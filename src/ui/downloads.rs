use crate::downloads::Action;
use crate::i18n;
use crate::icons;
use crate::launcher;
use crate::model::{GameSource, Lang};
use crate::state::{GameshelfApp, Message};
fn speed(b: u64) -> String {
    format!("{:.1} MB/s", b as f64 / 1e6)
}
fn bytes(b: u64) -> String {
    if b >= 1_000_000_000 {
        format!("{:.2} GB", b as f64 / 1e9)
    } else if b >= 1_000_000 {
        format!("{:.1} MB", b as f64 / 1e6)
    } else if b >= 1000 {
        format!("{:.1} kB", b as f64 / 1e3)
    } else {
        format!("{b} B")
    }
}
fn time_left(s: u64) -> String {
    if s >= 3600 {
        format!("{} h {:02} min", s / 3600, s % 3600 / 60)
    } else if s >= 60 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{s} s")
    }
}

use crate::theme::{self, GradientProgressBar, LaunchPulseBar};
use crate::ui::prompts::{self, PromptBtn};
use crate::ui::studio;
use iced::widget::text::Wrapping;
use iced::widget::{button, canvas, column, container, image, row, svg, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

fn status_dot_line<'a>(label: String, dot_color: Color, txt_color: Color) -> Element<'a, Message> {
    let dot = container(Space::with_width(7).height(7)).style(move |_| container::Style {
        background: Some(Background::Color(dot_color)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    row![
        dot,
        text(label)
            .size(13)
            .line_height(1.0)
            .font(theme::font_semibold())
            .color(txt_color),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn compact_btn<'a>(
    prompt: Option<(crate::model::ControllerBrand, PromptBtn, Color)>,
    label: impl Into<String>,
    kind: u8, // 0=normal pause, 1=primary, 2=amber retry, 3=ghost cancel
    msg: Message,
    pal: theme::Palette,
) -> Element<'a, Message> {
    let txt_color = match kind {
        2 => Color::from_rgb(0.992, 0.831, 0.302),
        3 => theme::TEXT_MUTED,
        _ => Color::WHITE,
    };

    button(prompts::aligned_btn_content(
        prompt,
        label,
        12.0,
        txt_color,
        34.0,
    ))
    .height(Length::Fixed(34.0))
    .padding([0, 14])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            let bg = match kind {
                1 => Color::from_rgb(
                    (0.25 + pal.accent.r * 0.25).min(0.62),
                    (0.18 + pal.accent.g * 0.22).min(0.55),
                    (0.38 + pal.accent.b * 0.28).min(0.75),
                ),
                2 => Color::from_rgba(0.961, 0.620, 0.043, if hov { 0.22 } else { 0.14 }),
                3 => {
                    if hov {
                        Color::from_rgba(0.949, 0.612, 0.659, 0.09)
                    } else {
                        Color::TRANSPARENT
                    }
                }
                _ => {
                    if hov {
                        Color::from_rgb(0.22, 0.18, 0.30)
                    } else {
                        Color::from_rgb(0.157, 0.129, 0.208)
                    }
                }
            };
            let border_c = match kind {
                1 => {
                    if hov {
                        Color::WHITE
                    } else {
                        pal.accent_bright
                    }
                }
                2 => {
                    if hov {
                        Color::WHITE
                    } else {
                        Color::from_rgba(0.984, 0.749, 0.141, 0.48)
                    }
                }
                3 => {
                    if hov {
                        Color::from_rgba(0.949, 0.612, 0.659, 0.45)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.15)
                    }
                }
                _ => {
                    if hov {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                    }
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: txt_color,
                border: Border {
                    radius: 8.0.into(),
                    width: 1.0,
                    color: border_c,
                },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}

fn poster_box<'a>(
    handle: Option<&image::Handle>,
    title: &str,
    w: f32,
    h: f32,
) -> Element<'a, Message> {
    if let Some(hd) = handle {
        let r = (14.0 * (w / 280.0)).clamp(6.0, 12.0);
        return container(
            image(hd.clone())
                .width(w)
                .height(h)
                .content_fit(ContentFit::Cover),
        )
        .width(w)
        .height(h)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.09, 0.07, 0.12))),
            border: Border {
                radius: r.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
            },
            ..Default::default()
        })
        .into();
    }
    let short: String = title
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join("\n");
    container(
        text(short)
            .size(if w >= 90.0 { 12.5 } else { 10.5 })
            .font(theme::font_bold())
            .color(Color::WHITE),
    )
    .width(w)
    .height(h)
    .center_x(w)
    .center_y(h)
    .padding(6)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.24, 0.18, 0.34))),
        border: Border {
            radius: 12.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
        },
        ..Default::default()
    })
    .into()
}

fn source_tag_short(src: GameSource) -> &'static str {
    match src {
        GameSource::Steam => "STEAM",
        GameSource::Epic => "EPIC",
        GameSource::Gog => "GOG",
        GameSource::Ubisoft => "UPLAY",
        GameSource::Ea => "EA",
        GameSource::Xbox => "XBOX",
        GameSource::Minecraft => "MC",
        GameSource::Rockstar => "ROCKSTAR",
        GameSource::BattleNet => "BNET",
        GameSource::Riot => "RIOT",
        GameSource::HoyoPlay => "HOYO",
        GameSource::Itch => "ITCH",
        GameSource::Custom => "PC",
        GameSource::Emulator => "EMU",
    }
}

pub fn view<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let mint = Color::from_rgb(0.663, 0.863, 0.800);
    let coral = Color::from_rgb(0.949, 0.612, 0.659);
    let amber_dot = Color::from_rgb(0.992, 0.831, 0.302);
    let waiting_dot = Color::from_rgba(0.71, 0.66, 0.75, 0.58);

    let pending = &app.config.ui.pending_launcher_installs;
    let active_jobs = &app.active_downloads;
    let completed = &app.completed_downloads;

    let speed_str = if let Some(row) = active_jobs
        .iter()
        .find(|r| r.live_at.is_some() && !r.paused && r.phase == "Downloading")
    {
        let age = row.age_secs.unwrap_or_default().max(row.stale_secs);
        format!(
            "{}   ·   {}  {} s",
            row.provider.label(),
            i18n::t(lang, "Last sample", "Ultimo dato"),
            age
        )
    } else if let Some((rate, age)) = app.downloads.client_rate {
        format!(
            "Steam  {}  ·  {}  {} s",
            speed(rate),
            i18n::t(lang, "Last sample", "Ultimo dato"),
            age
        )
    } else {
        String::new()
    };

    let steam_queue = crate::downloads::steam_queue_action(active_jobs);
    let description = if active_jobs.is_empty() && pending.is_empty() && !completed.is_empty() {
        i18n::t(
            lang,
            "No downloads in progress.",
            "Nessun download in corso.",
        )
    } else {
        ""
    };
    let mut header_right = row![].spacing(14).align_y(Alignment::Center);
    if !speed_str.is_empty() {
        header_right = header_right.push(text(speed_str).size(13).color(theme::TEXT_MUTED));
    }
    if let Some((job, act)) = steam_queue.clone() {
        let lbl = match act {
            Action::PauseAll => i18n::t(lang, "PAUSE STEAM QUEUE", "SOSPENDI CODA STEAM"),
            _ => i18n::t(lang, "RESUME STEAM QUEUE", "RIPRENDI CODA STEAM"),
        };
        header_right = header_right.push(compact_btn(
            Some((
                app.controller_brand,
                PromptBtn::Y,
                Color::from_rgb(0.984, 0.827, 0.424),
            )),
            lbl,
            0,
            Message::DownloadAction(job, act),
            pal,
        ));
    }
    let header = row![
        column![
            text(i18n::t(
                lang,
                "Downloads & Installs",
                "Download e Installazioni"
            ))
            .size(24)
            .font(theme::font_bold())
            .color(Color::WHITE),
            text(description).size(13.5).color(theme::TEXT_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill),
        header_right,
    ]
    .align_y(Alignment::Center);

    let mut list_col = column![].spacing(16).width(Length::Fill);
    let mut item_idx: usize = 0;

    // 1. Queued games waiting for store launcher prerequisites (A3 Tall Poster Split)
    for p in pending {
        let focused = app.downloads_focus_idx == item_idx;
        item_idx += 1;

        let epic = p.source == GameSource::Epic;
        let running = epic && app.epic.running(&p.game_id);
        let launcher_ready = !epic && launcher::is_store_launcher_installed(p.source);
        let failed_err = app.pending_launcher_failed.get(&p.game_id);
        let launcher_name = launcher::store_launcher_info(p.source)
            .map(|i| i.name)
            .unwrap_or("Store Launcher");
        let cover = app
            .cover_handles
            .get(&(p.game_id.clone(), false))
            .or_else(|| app.cover_handles.get(&(p.game_id.clone(), true)));

        let game_status = if epic {
            status_dot_line(
                i18n::t(lang, "Queued in GameShelf", "In coda in GameShelf").to_string(),
                waiting_dot,
                theme::TEXT_MUTED,
            )
        } else if launcher_ready {
            status_dot_line(
                i18n::t(
                    lang,
                    "Launcher ready — press INSTALL GAME to start",
                    "Launcher pronto — premi INSTALLA GIOCO",
                )
                .to_string(),
                mint,
                mint,
            )
        } else if failed_err.is_some() {
            status_dot_line(
                match lang {
                    Lang::En => format!("Waiting for {launcher_name} retry"),
                    Lang::It => format!("In attesa di riprovare {launcher_name}"),
                },
                waiting_dot,
                theme::TEXT_MUTED,
            )
        } else {
            status_dot_line(
                match lang {
                    Lang::En => format!("Waiting for {launcher_name}"),
                    Lang::It => format!("In attesa di {launcher_name}"),
                },
                waiting_dot,
                theme::TEXT_MUTED,
            )
        };

        let mut actions = row![].spacing(14).align_y(Alignment::Center);
        if launcher_ready {
            actions = actions.push(compact_btn(
                Some((
                    app.controller_brand,
                    PromptBtn::Confirm,
                    Color::from_rgb(0.494, 0.886, 0.659),
                )),
                i18n::t(lang, "INSTALL GAME", "INSTALLA GIOCO"),
                1,
                Message::InstallPendingGameNow(p.game_id.clone()),
                pal,
            ));
        }
        if !running {
            actions = actions.push(compact_btn(
                Some((
                    app.controller_brand,
                    PromptBtn::Y,
                    Color::from_rgb(0.984, 0.827, 0.424),
                )),
                i18n::t(lang, "REMOVE", "RIMUOVI"),
                3,
                Message::RemovePendingLauncher(p.game_id.clone()),
                pal,
            ));
        }
        let top_row = row![
            column![
                text(p.game_title.clone())
                    .size(21)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                text(i18n::source_label(lang, p.source))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                game_status,
            ]
            .spacing(4)
            .width(Length::Fill),
            actions,
        ]
        .spacing(16)
        .align_y(Alignment::Center);

        let launcher_status = if epic {
            let msg = if running {
                app.epic.running_label(lang)
            } else if let Some(result) = app.epic.last.get(&p.game_id) {
                result.label(lang)
            } else {
                i18n::t(
                    lang,
                    "Choose Continue to check the launcher.",
                    "Scegli Continua per controllare il launcher.",
                )
            };
            status_dot_line(msg.to_string(), waiting_dot, theme::TEXT_MUTED)
        } else if launcher_ready {
            status_dot_line(
                i18n::t(lang, "Installed · Ready", "Installato · Pronto").to_string(),
                mint,
                mint,
            )
        } else if failed_err.is_some() {
            status_dot_line(
                i18n::t(
                    lang,
                    "Installer failed to launch",
                    "Avvio installer non riuscito",
                )
                .to_string(),
                coral,
                coral,
            )
        } else {
            status_dot_line(
                i18n::t(
                    lang,
                    "Waiting for launcher installation",
                    "In attesa del launcher",
                )
                .to_string(),
                pal.accent_bright,
                pal.accent_bright,
            )
        };

        let mono = container(
            text(source_tag_short(p.source))
                .size(10.5)
                .font(theme::font_bold())
                .color(Color::WHITE),
        )
        .width(38)
        .height(38)
        .center_x(38)
        .center_y(38)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.18, 0.145, 0.25))),
            border: Border {
                radius: 9.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
            },
            ..Default::default()
        });

        let bar_mid: Element<'_, Message> = if launcher_ready || epic {
            Space::with_width(Length::Fill).into()
        } else if failed_err.is_some() {
            container(
                canvas(GradientProgressBar {
                    ratio: 0.25,
                    height: 8.0,
                })
                .width(Length::Fill)
                .height(8),
            )
            .width(Length::Fill)
            .into()
        } else {
            container(
                canvas(LaunchPulseBar {
                    phase: (app.wave_time * 0.45) % 1.0,
                    preset,
                })
                .width(Length::Fill)
                .height(8),
            )
            .width(Length::Fill)
            .into()
        };

        let mut band_row = row![
            row![
                mono,
                column![
                    text(launcher_name)
                        .size(14)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    launcher_status,
                ]
                .spacing(2),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            bar_mid,
        ]
        .spacing(16)
        .align_y(Alignment::Center);

        if !launcher_ready && !running {
            band_row = band_row.push(compact_btn(
                Some((
                    app.controller_brand,
                    PromptBtn::Confirm,
                    Color::from_rgb(0.494, 0.886, 0.659),
                )),
                if epic {
                    i18n::t(lang, "CONTINUE", "CONTINUA")
                } else {
                    i18n::t(lang, "OPEN DOWNLOAD PAGE", "APRI PAGINA DOWNLOAD")
                },
                2,
                Message::RetryPendingLauncher(p.game_id.clone()),
                pal,
            ));
        }

        let strip_color = if launcher_ready {
            mint
        } else if failed_err.is_some() {
            coral
        } else {
            pal.accent_bright
        };
        let sub_band = container(
            row![
                container(Space::with_width(3).height(40)).style(move |_| container::Style {
                    background: Some(Background::Color(strip_color)),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                container(band_row).width(Length::Fill).padding([12, 16]),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.086, 0.067, 0.122))),
            border: Border {
                radius: 11.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
            },
            ..Default::default()
        });

        let a3_card = container(
            row![
                poster_box(cover, &p.game_title, 102.0, 140.0),
                column![top_row, sub_band].spacing(16).width(Length::Fill),
            ]
            .spacing(22)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([20, 24])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.125, 0.102, 0.165))),
            border: Border {
                radius: 18.0.into(),
                width: if focused { 1.8 } else { 1.2 },
                color: if focused {
                    pal.accent_bright
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.13)
                },
            },
            ..Default::default()
        });

        list_col = list_col.push(a3_card);
    }

    // 2. One card per provider job, including external handoffs.
    for dl in active_jobs {
        if dl.provider == crate::provider_core::ProviderId::Steam {
            crate::download_trace::observe("view", dl);
        }
        let focused = app.downloads_focus_idx == item_idx;
        item_idx += 1;

        let gid = dl.library_id();
        let cover = app
            .cover_handles
            .get(&(gid.clone(), false))
            .or_else(|| app.cover_handles.get(&(gid, true)));
        let ratio = if dl.bytes_to_download > 0 {
            (dl.bytes_downloaded as f64 / dl.bytes_to_download as f64) as f32
        } else {
            0.0
        };
        let pct = crate::downloads::percent(dl.bytes_downloaded, dl.bytes_to_download);
        let phase = match dl.phase.as_str() {
            "EpicInstalling" => i18n::t(
                lang,
                "Installation incomplete. Check Epic for details.",
                "Installazione incompleta. Controlla Epic per i dettagli.",
            ),
            "Handoff" if dl.provider == crate::provider_core::ProviderId::Epic => i18n::t(
                lang,
                "Finish installation in Epic, then check here.",
                "Completa in Epic e verifica qui.",
            ),
            "Handoff" => i18n::t(
                lang,
                "Continue in the launcher. Rescan once installed.",
                "Continua nel launcher. Ripeti la scansione dopo l'installazione.",
            ),
            "Awaiting" | "Started" if dl.provider != crate::provider_core::ProviderId::Steam => {
                i18n::t(lang, "Waiting for an update", "In attesa di aggiornamenti")
            }
            "Missing" | "Unconfirmed" if dl.provider != crate::provider_core::ProviderId::Steam => {
                i18n::t(lang, "Check the launcher", "Controlla il launcher")
            }
            "Scheduled" => i18n::t(
                lang,
                "Up next in Gameshelf · Keep Gameshelf open and Steam signed in",
                "In coda su Gameshelf · Tieni Gameshelf aperto e resta connesso a Steam",
            ),
            "Held" => i18n::t(lang, "On hold in Gameshelf", "In pausa su Gameshelf"),
            "Awaiting" => i18n::t(
                lang,
                "Waiting for Steam to start the install…",
                "In attesa che Steam avvii l’installazione…",
            ),
            "Unconfirmed" => i18n::t(
                lang,
                "No download detected. Check Steam before trying again.",
                "Nessun download rilevato. Controlla Steam prima di riprovare.",
            ),
            "Missing" => i18n::t(
                lang,
                "Status unavailable · Check Steam or reconnect the drive",
                "Stato non disponibile · Controlla Steam o ricollega l’unità",
            ),
            "Failed" => i18n::t(lang, "Download interrupted", "Download interrotto"),
            "Preallocating" => i18n::t(lang, "Allocating space", "Allocazione dello spazio"),
            "Queued" => i18n::t(lang, "Queued", "In coda"),
            "Paused" => i18n::t(lang, "Paused", "In pausa"),
            "Started" => i18n::t(
                lang,
                "Waiting for a Steam checkpoint",
                "In attesa di dati da Steam",
            ),
            "Verifying" => i18n::t(lang, "Verifying files", "Verifica dei file"),
            "Staging" => i18n::t(lang, "Unpacking files", "Decompressione dei file"),
            "Committing" | "Finishing" => i18n::t(
                lang,
                "Finishing installation",
                "Completamento installazione",
            ),
            "Downloading" | "Preparing" if dl.stale_secs >= 10 => {
                i18n::t(lang, "Limited updates", "Dati limitati")
            }
            "Downloading" | "Preparing" if dl.stale_secs >= 3 => {
                i18n::t(lang, "Updating…", "Aggiornamento…")
            }
            "Downloading" => i18n::t(lang, "Downloading", "Download in corso"),
            _ => i18n::t(lang, "Preparing", "Preparazione"),
        };
        let mut label = phase.to_string();
        if dl.phase == "Staging" {
            if let Some((done, total)) = dl.staged.filter(|&(_, t)| t > 0) {
                let pct = crate::downloads::percent(done, total);
                label.push_str(&format!("  {pct}%"));
            }
        }
        let color = match dl.phase.as_str() {
            "Failed" | "Missing" | "Unconfirmed" => amber_dot,
            "Queued" | "Paused" | "Held" | "Scheduled" => theme::TEXT_MUTED,
            "Downloading" => mint,
            _ => pal.accent_bright,
        };
        let status = status_dot_line(label, color, color);
        let source = if matches!(dl.phase.as_str(), "Scheduled" | "Held") {
            "Gameshelf"
        } else {
            dl.provider.label()
        };
        let sub_dir = match dl.install_dir.as_deref() {
            Some(dir) => format!("{source}   ·   {dir}"),
            None => format!("{source}   ·   AppID {}", dl.appid),
        };
        let mut metrics = Vec::new();
        if let Some(rate) = dl.speed_bps {
            metrics.push(format!("≈ {}", speed(rate)));
        }
        if let Some(peak) = dl.peak_bps {
            metrics.push(format!(
                "{} {}",
                i18n::t(lang, "Peak", "Picco"),
                speed(peak)
            ));
        }
        if let Some(eta) = dl.eta_secs {
            metrics.push(format!(
                "{} ≈ {}",
                i18n::t(lang, "Transfer left", "Tempo residuo"),
                time_left(eta)
            ));
        }
        if dl.speed_bps.is_none() && matches!(dl.phase.as_str(), "Started" | "Downloading") {
            if let Some(age) = dl.age_secs {
                metrics.push(format!(
                    "{} {}",
                    i18n::t(lang, "Last update", "Ultimo dato"),
                    time_left(age.max(dl.stale_secs))
                ));
            }
        }
        let spd = metrics.join("    ·    ");
        let transfer = if matches!(dl.phase.as_str(), "Handoff" | "EpicInstalling") {
            i18n::t(lang, "Progress unavailable", "Progresso non disponibile").into()
        } else if dl.bytes_to_download > 0 {
            format!(
                "{pct}%   ·   {} / {}",
                bytes(dl.bytes_downloaded),
                bytes(dl.bytes_to_download)
            )
        } else {
            i18n::t(lang, "Size pending", "Dimensione da confermare").to_string()
        };
        let mut action_btn = row![].spacing(8).align_y(Alignment::Center);
        for (i, act) in crate::downloads::card_actions(dl).into_iter().enumerate() {
            let txt = match act {
                Action::PauseAll => i18n::t(lang, "PAUSE STEAM QUEUE", "SOSPENDI CODA STEAM"),
                Action::ResumeAll => i18n::t(lang, "RESUME STEAM QUEUE", "RIPRENDI CODA STEAM"),
                Action::Check => i18n::t(lang, "CHECK INSTALL", "VERIFICA"),
                Action::Manage if dl.provider == crate::provider_core::ProviderId::Epic => {
                    i18n::t(lang, "MANAGE IN EPIC", "GESTISCI SU EPIC")
                }
                Action::Manage => i18n::t(lang, "MANAGE IN STEAM", "GESTISCI SU STEAM"),
                Action::Pause => i18n::t(lang, "PAUSE", "PAUSA"),
                Action::Resume => i18n::t(lang, "RESUME", "RIPRENDI"),
                Action::Cancel => i18n::t(lang, "CANCEL", "ANNULLA"),
                Action::Dismiss => i18n::t(lang, "DISMISS", "CHIUDI"),
                Action::First => i18n::t(lang, "MOVE UP NEXT", "SCARICA PER PRIMO"),
                Action::Wizard => i18n::t(lang, "CONTINUE IN STEAM", "CONTINUA SU STEAM"),
            };
            let prompt = if matches!(act, Action::Cancel | Action::Dismiss) {
                PromptBtn::X
            } else if i == 0 {
                PromptBtn::Confirm
            } else {
                PromptBtn::Y
            };
            let kind = if i == 0 {
                1
            } else if matches!(act, Action::Cancel | Action::Dismiss) {
                3
            } else {
                0
            };
            action_btn = action_btn.push(compact_btn(
                Some((
                    app.controller_brand,
                    prompt,
                    if kind == 3 { coral } else { mint },
                )),
                txt,
                kind,
                Message::DownloadAction(dl.job(), act),
                pal,
            ));
        }

        let card = container(
            row![
                poster_box(cover, &dl.title, 102.0, 140.0),
                column![
                    row![
                        column![
                            text(dl.title.clone())
                                .size(21)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            text(sub_dir)
                                .wrapping(Wrapping::None)
                                .size(13)
                                .color(theme::TEXT_MUTED),
                            status,
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        action_btn,
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center),
                    column![
                        if dl.bytes_to_download > 0 {
                            Element::from(
                                canvas(GradientProgressBar { ratio, height: 9.0 })
                                    .width(Length::Fill)
                                    .height(9),
                            )
                        } else {
                            Element::from(Space::with_height(0))
                        },
                        row![
                            text(transfer)
                                .size(12.5)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            Space::with_width(Length::Fill),
                            text(spd).size(12.5).color(theme::TEXT_MUTED),
                        ],
                    ]
                    .spacing(7),
                ]
                .spacing(16)
                .width(Length::Fill),
            ]
            .spacing(22)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([20, 24])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.125, 0.102, 0.165))),
            border: Border {
                radius: 18.0.into(),
                width: if focused { 1.8 } else { 1.2 },
                color: if focused {
                    pal.accent_bright
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.13)
                },
            },
            ..Default::default()
        });
        list_col = list_col.push(card);
    }

    // 3. Calm Empty State
    if pending.is_empty() && active_jobs.is_empty() && completed.is_empty() {
        list_col = list_col.push(
            container(
                column![
                    svg(icons::download_icon()).width(30).height(30),
                    text(i18n::t(lang, "All Caught Up", "Tutto aggiornato"))
                        .size(18)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "Select any uninstalled game on your shelf and press INSTALL to queue it here.",
                        "Seleziona un gioco non installato sullo scaffale e premi INSTALLA per seguirlo qui.",
                    ))
                    .size(13.5)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([36, 24])
            .center_x(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.125, 0.102, 0.165))),
                border: Border {
                    radius: 18.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                },
                ..Default::default()
            }),
        );
    }

    // 4. Recently Completed (Bigger 64x86 covers)
    if !completed.is_empty() {
        list_col = list_col.push(
            text(i18n::t(lang, "Recently completed", "Completati di recente"))
                .size(16)
                .font(theme::font_semibold())
                .color(theme::TEXT_MUTED),
        );
        for c in completed {
            let focused = app.downloads_focus_idx == item_idx;
            item_idx += 1;
            let cover = app
                .cover_handles
                .get(&(c.game_id.clone(), false))
                .or_else(|| app.cover_handles.get(&(c.game_id.clone(), true)));
            let gid = c.game_id.clone();
            let mut summary = i18n::source_label(lang, c.source).to_string();
            if let Some(done) = c.transferred {
                summary.push_str(&format!(
                    "   ·   {} {}",
                    bytes(done),
                    i18n::t(lang, "downloaded", "scaricati")
                ));
            }
            if let Some(peak) = c.peak_bps {
                summary.push_str(&format!(
                    "   ·   {} {}",
                    i18n::t(lang, "Peak", "Picco"),
                    speed(peak)
                ));
            }

            let busy = app.uninstall_in_progress.as_deref() == Some(&gid);
            let controls: Element<'_, Message> = if busy {
                text(i18n::t(lang, "Uninstalling…", "Disinstallazione…"))
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .into()
            } else {
                row![
                    compact_btn(
                        Some((app.controller_brand, PromptBtn::X, coral)),
                        if c.source == GameSource::Epic {
                            i18n::t(lang, "MANAGE IN EPIC", "GESTISCI IN EPIC")
                        } else {
                            i18n::t(lang, "UNINSTALL", "DISINSTALLA")
                        },
                        3,
                        Message::RequestUninstallGame(gid.clone()),
                        pal,
                    ),
                    compact_btn(
                        Some((app.controller_brand, PromptBtn::Confirm, mint)),
                        i18n::t(lang, "PLAY", "GIOCA"),
                        1,
                        Message::LaunchGameById(gid),
                        pal,
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into()
            };
            let row_card = container(
                row![
                    poster_box(cover, &c.title, 64.0, 86.0),
                    column![
                        text(c.title.clone())
                            .size(18)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                        text(summary).size(12.5).color(theme::TEXT_MUTED),
                        status_dot_line(
                            if busy {
                                "Steam"
                            } else {
                                i18n::t(
                                    lang,
                                    "Installed · Ready to play",
                                    "Installato · Pronto da avviare",
                                )
                            }
                            .to_string(),
                            if busy { amber_dot } else { mint },
                            mint,
                        ),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    controls,
                ]
                .spacing(18)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([14, 22])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.125, 0.102, 0.165))),
                border: Border {
                    radius: 16.0.into(),
                    width: if focused { 1.8 } else { 1.2 },
                    color: if focused {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                    },
                },
                ..Default::default()
            });
            list_col = list_col.push(row_card);
        }
    }

    let mut footer_row = row![
        prompts::pair(
            app.controller_brand,
            PromptBtn::PrevTab,
            i18n::t(lang, "Switch View", "Cambia Vista"),
            pal.accent_bright,
            13.0,
        ),
        prompts::pair(
            app.controller_brand,
            PromptBtn::Back,
            i18n::t(lang, "Back to Shelf", "Torna allo Scaffale"),
            pal.accent_bright,
            13.0,
        ),
    ]
    .spacing(22)
    .align_y(Alignment::Center);
    if let Some((_, act)) = steam_queue {
        footer_row = footer_row.push(prompts::pair(
            app.controller_brand,
            PromptBtn::Y,
            match act {
                Action::PauseAll => i18n::t(lang, "Pause Steam Queue", "Sospendi coda Steam"),
                _ => i18n::t(lang, "Resume Steam Queue", "Riprendi coda Steam"),
            },
            pal.accent_bright,
            13.0,
        ));
    }
    footer_row = footer_row
        .push(Space::with_width(Length::Fill))
        .push(
            text(i18n::t(
                lang,
                "Gameshelf · Downloads",
                "Gameshelf · Download",
            ))
            .size(12)
            .color(theme::TEXT_MUTED),
        );

    let footer = container(footer_row)
    .width(Length::Fill)
    .height(Length::Fixed(48.0))
    .padding([0, 32])
    .center_y(48.0)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.075, 0.063, 0.094, 0.72,
        ))),
        border: Border {
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            ..Default::default()
        },
        ..Default::default()
    });

    container(
        column![
            container(
                column![
                    header,
                    studio::hidden_vscroll(list_col)
                        .id(iced::widget::scrollable::Id::new("download-list"))
                        .height(Length::Fill),
                ]
                .spacing(20)
                .max_width(1140.0)
                .width(Length::Fill)
                .height(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .padding([18, 36]),
            footer,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.055, 0.045, 0.082, 0.79,
        ))),
        ..Default::default()
    })
    .into()
}
