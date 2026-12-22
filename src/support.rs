//! Small, read-only report shared by standard and developer builds.
use crate::{
    i18n::t,
    model::Lang,
    state::{GameshelfApp, Message},
};
use iced::Task;
use std::io::Write;

pub const REVISION: &str = env!("GAMESHELF_REVISION");
pub const PROFILE: &str = env!("GAMESHELF_PROFILE");

pub fn summary(app: &GameshelfApp) -> String {
    let l = app.config.language;
    let installed = app.games.iter().filter(|g| g.installed).count();
    let missing = app
        .games
        .iter()
        .filter(|g| crate::providers::evidence(g) == crate::provider_core::Evidence::MissingPath)
        .count();
    let mode = if crate::net::offline() {
        t(l, "offline", "offline")
    } else {
        t(l, "online allowed", "rete consentita")
    };
    let locked = if crate::storage::settings_locked() {
        t(l, "read only", "sola lettura")
    } else {
        t(l, "unlocked", "sbloccate")
    };
    let steam = if app.config.steam.enabled {
        t(l, "enabled", "attivo")
    } else {
        t(l, "disabled", "disattivato")
    };
    let version = env!("CARGO_PKG_VERSION");
    let jobs = app.active_downloads.len();
    let total = app.games.len();
    let header = format!("Gameshelf {version}   /   {PROFILE}   /   {REVISION}");
    match l{
        Lang::En=>format!("{header}\n\nNetwork policy    {mode}\nSettings    {locked}\nSteam integration    {steam}\n\nLibrary    {installed} installed of {total}\nMissing local paths    {missing}\nDownloads and handoffs    {jobs}"),
        Lang::It=>format!("{header}\n\nAccesso alla rete    {mode}\nImpostazioni    {locked}\nSupporto Steam    {steam}\n\nLibreria    {installed} installati su {total}\nPercorsi locali mancanti    {missing}\nDownload e richieste esterne    {jobs}")
    }
}

pub fn export(preview: String) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                let path = rfd::FileDialog::new()
                    .set_file_name(format!(
                        "Gameshelf-{}.txt",
                        chrono::Local::now().format("%Y%m%d-%H%M%S")
                    ))
                    .add_filter("Text", &["txt"])
                    .save_file()?;
                Some(
                    std::fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(path)
                        .and_then(|mut file| file.write_all(preview.as_bytes()))
                        .is_ok(),
                )
            })
            .await
            .unwrap_or(Some(false))
        },
        Message::DiagnosticSaved,
    )
}
