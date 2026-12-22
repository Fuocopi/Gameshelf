//! Optional second iced window. No tools, observers or simulations in standard builds.
mod cases;
pub(crate) mod events;
mod health;
#[cfg(feature = "profiling")]
mod perf;
mod trace;
mod view;

use crate::{
    gamepad::{self, GamepadMsg, NavButton},
    model::GameSource,
    state::{GameshelfApp, Message},
    support,
};
use cases::{Plan, Run};
use iced::{
    keyboard::{key::Named, Event as KeyEvent, Key},
    window, Subscription, Task,
};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Console,
    Tests,
    Health,
    Network,
    SteamTrace,
    #[cfg(feature = "profiling")]
    Performance,
    #[cfg(feature = "simulation")]
    Simulation,
}
const PAGES: &[Page] = &[
    Page::Console,
    Page::Tests,
    Page::Health,
    Page::Network,
    Page::SteamTrace,
    #[cfg(feature = "profiling")]
    Page::Performance,
    #[cfg(feature = "simulation")]
    Page::Simulation,
];
#[derive(Debug, Clone)]
pub enum Action {
    Enable,
    EnableAndOpen,
    Open,
    Close,
    Window(window::Id, window::Event),
    Tick,
    Page(Page),
    Query(String),
    Job(String),
    Op(String),
    Clear,
    Select(u64),
    Pause,
    Copy,
    Export,
    Inspect,
    Health(u64, Option<Vec<health::Check>>),
    Pick(usize),
    Skip(usize),
    Execute(Plan),
    Finished(u64, Option<Vec<Run>>),
    Trace(u64),
    Watch { app: u32, active: bool },
    EndWatch,
    ShowReplay(bool),
    SaveTrace,
}

struct Observer {
    alive: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}
impl Observer {
    fn start(root: std::path::PathBuf) -> Option<Self> {
        if crate::download_trace::tracing() {
            return None;
        }
        let alive = Arc::new(AtomicBool::new(true));
        let running = alive.clone();
        let handle = std::thread::Builder::new()
            .name("diagnostic-focus".into())
            .spawn(move || {
                while running.load(Ordering::Acquire) {
                    crate::platform::windows::observe_focus(
                        root.clone(),
                        crate::download_trace::event,
                        || running.load(Ordering::Acquire),
                    )
                }
            })
            .ok()?;
        Some(Self {
            alive,
            handle: Some(handle),
        })
    }
}
impl Drop for Observer {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        if let Some(thread) = self.handle.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
pub struct Tools {
    #[cfg(debug_assertions)]
    hidden_check: bool,
    pub enabled: bool,
    pub main: Option<window::Id>,
    window: Option<window::Id>,
    session: u64,
    focused: bool,
    page: Page,
    paused: bool,
    rows: Vec<events::Entry>,
    capture: Option<trace::Capture>,
    replay: Option<trace::Capture>,
    query: String,
    job: String,
    op: String,
    selected: HashSet<u64>,
    observer: Option<Observer>,
    health: Vec<health::Check>,
    checked_at: String,
    checking: bool,
    case: usize,
    history: Vec<Run>,
    skipped: HashSet<usize>,
    busy: bool,
    notice: Option<(&'static str, &'static str)>,
    #[cfg(feature = "profiling")]
    perf: Option<perf::Perf>,
}

pub fn window_events() -> Subscription<Message> {
    window::events().map(|(id, ev)| Message::Tools(Action::Window(id, ev)))
}
impl Tools {
    pub fn is_window(&self, id: window::Id) -> bool {
        self.window == Some(id)
    }
    pub fn subscription(&self) -> Subscription<Message> {
        if self.window.is_none() {
            return Subscription::none();
        }
        let tick = iced::time::every(Duration::from_millis(
            if matches!(self.page, Page::Console | Page::Network) {
                350
            } else {
                1000
            },
        ))
        .map(|_| Message::Tools(Action::Tick));
        #[cfg(feature = "profiling")]
        if let (Some(perf), Some(main)) = (&self.perf, self.main) {
            return Subscription::batch([tick, perf.observe(main)]);
        }
        tick
    }
    fn begin(&mut self, id: window::Id, root: Option<std::path::PathBuf>) {
        if self.window.is_some() {
            return;
        }
        self.session = events::begin();
        self.window = Some(id);
        self.observer = root.and_then(Observer::start);
        self.page = Page::Console;
        self.paused = false;
        self.reset_filters();
        self.notice = None;
    }
    fn stop(&mut self) {
        self.observer = None;
        events::end(self.session);
        self.session = 0;
        self.window = None;
        self.focused = false;
        self.rows.clear();
        self.capture = None;
        self.replay = None;
        self.reset_filters();
        self.busy = false;
        self.checking = false;
        #[cfg(feature = "profiling")]
        {
            self.perf = None;
        }
    }
    fn switch(&mut self, p: Page) {
        #[cfg(feature = "profiling")]
        if p != self.page {
            self.perf = (p == Page::Performance).then(|| {
                let mut perf = perf::Perf::default();
                perf.start();
                perf
            });
        }
        self.page = p;
        if p == Page::SteamTrace {
            self.capture = events::capture(self.session, false);
        }
        self.notice = None;
        if !self.paused && matches!(p, Page::Console | Page::Network) {
            self.refresh()
        }
    }
    fn reset_filters(&mut self) {
        self.job.clear();
        self.query.clear();
        self.op.clear();
        self.selected.clear();
    }
    fn refresh(&mut self) {
        self.rows = events::snapshot(self.session);
        self.selected
            .retain(|key| self.rows.iter().any(|e| e.key == *key));
    }
    fn visible(&self) -> Vec<&events::Entry> {
        let q = self.query.to_ascii_lowercase();
        self.rows
            .iter()
            .filter(|e| {
                (self.page != Page::Network || e.group == "HTTP")
                    && (self.job.is_empty() || e.job == self.job.parse().ok())
                    && (self.op.is_empty() || Some(e.op) == self.op.parse().ok())
                    && (q.is_empty() || e.line().to_ascii_lowercase().contains(&q))
            })
            .collect()
    }
    fn selection(&self) -> String {
        self.visible()
            .into_iter()
            .filter(|e| self.selected.is_empty() || self.selected.contains(&e.key))
            .map(|e| e.line())
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn client(&self) -> String {
        self.health
            .iter()
            .find(|h| h.source == GameSource::Steam)
            .map_or_else(|| "?".to_string(), |h| h.version.clone())
    }
    fn current(&self, r: &Run) -> bool {
        r.client == self.client() && r.build == cases::build()
    }
    fn trace_data(&self) -> Option<&trace::Capture> {
        self.replay.as_ref().or(self.capture.as_ref())
    }

    fn open_trace(&mut self, op: u64) {
        self.reset_filters();
        self.op = op.to_string();
        self.paused = false;
        self.switch(Page::Console);
        if self.visible().is_empty() {
            self.notice = Some(("Event history expired", "Cronologia eventi scaduta"))
        }
    }
    fn nav(&self, btn: NavButton) -> Option<Action> {
        let idx = PAGES.iter().position(|p| *p == self.page)?;
        Some(match btn {
            NavButton::Back => Action::Close,
            NavButton::PrevTab | NavButton::Left => {
                Action::Page(PAGES[(idx + PAGES.len() - 1) % PAGES.len()])
            }
            NavButton::NextTab | NavButton::Right => Action::Page(PAGES[(idx + 1) % PAGES.len()]),
            NavButton::Up if self.page == Page::Tests => Action::Pick(self.case.saturating_sub(1)),
            NavButton::Down if self.page == Page::Tests => {
                Action::Pick((self.case + 1).min(cases::LIVE))
            }
            NavButton::Confirm => match self.page {
                Page::Console | Page::Network => Action::Pause,
                Page::SteamTrace => Action::ShowReplay(self.replay.is_none()),
                Page::Health => Action::Inspect,
                Page::Tests if self.case < cases::OFFLINE => Action::Execute(Plan::One(self.case)),
                Page::Tests if self.case == cases::LIVE => Action::Execute(Plan::Corrected),
                _ => return None,
            },
            _ => return None,
        })
    }
}
impl Drop for Tools {
    fn drop(&mut self) {
        if self.session != 0 {
            self.stop()
        }
    }
}

impl GameshelfApp {
    pub(crate) fn window_title(&self, id: window::Id) -> String {
        if self.tools.is_window(id) {
            crate::i18n::t(
                self.config.language,
                "Gameshelf | Developer Tools",
                "Gameshelf | Strumenti sviluppatore",
            )
            .to_owned()
        } else {
            self.title()
        }
    }
    pub(crate) fn window_view(&self, id: window::Id) -> iced::Element<'_, Message> {
        if self.tools.is_window(id) {
            view::render(self).map(Message::Tools)
        } else {
            self.view()
        }
    }
    pub(crate) fn tools_input(&mut self, msg: &Message) -> Option<Task<Message>> {
        if matches!(msg,Message::KeyboardEvent(KeyEvent::KeyPressed{key:Key::Character(k),modifiers,..}) if modifiers.control()&&modifiers.shift()&&k.eq_ignore_ascii_case("d"))
        {
            return Some(self.tools_update(Action::EnableAndOpen));
        }
        if !self.tools.focused {
            return None;
        }
        let act = match msg {
            Message::KeyboardEvent(KeyEvent::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            }) => Some(Action::Close),
            Message::Gamepad(GamepadMsg::Nav(btn)) => self.tools.nav(*btn),
            Message::KeyboardEvent(_)
            | Message::KeyRepeatTick(_)
            | Message::Gamepad(GamepadMsg::StickZoom(_) | GamepadMsg::QuitComboTriggered) => None,
            _ => return None,
        };
        Some(act.map_or_else(Task::none, |action| self.tools_update(action)))
    }

    pub(crate) fn tools_update(&mut self, action: Action) -> Task<Message> {
        // Recheck the preview on click. A shelf or queue change invalidates
        // the earlier selection rather than silently watching a different game.
        if let Action::Watch { app, active } = &action {
            if trace::target(self) != Some((*app, *active)) {
                self.tools.notice =
                    Some(("Refresh the Steam selection", "Aggiorna la selezione Steam"));
                return Task::none();
            }
        }
        let t = &mut self.tools;
        match action {
            Action::Enable => {
                t.enabled = !t.enabled;
                self.studio_stage_idx = 0;
                if !t.enabled {
                    t.history.clear();
                    t.health.clear();
                    t.checked_at.clear();
                    t.skipped.clear();
                    return self.tools_update(Action::Close);
                }
            }
            Action::EnableAndOpen => {
                t.enabled = true;
                return self.tools_update(Action::Open);
            }
            Action::Open if t.enabled => {
                if let Some(id) = t.window {
                    return Task::batch([window::minimize(id, false), window::gain_focus(id)]);
                }
                let (id, open) = window::open(window::Settings {
                    size: iced::Size::new(1180., 765.),
                    min_size: Some(iced::Size::new(970., 575.)),
                    #[cfg(debug_assertions)]
                    visible: !t.hidden_check,
                    position: window::Position::Centered,
                    icon: crate::load_window_icon(),
                    exit_on_close_request: false,
                    ..Default::default()
                });
                t.begin(
                    id,
                    crate::scanners::steam::resolve_steam_path(&self.config.steam),
                );
                return open.map(|_| Message::Tools(Action::Inspect));
            }
            Action::Open => {}
            Action::Close => {
                if let Some(id) = t.window {
                    t.stop();
                    gamepad::WINDOW_FOCUSED.store(self.window_focused, Ordering::SeqCst);
                    return window::close(id);
                }
            }
            Action::Window(id, ev) => {
                if t.main == Some(id) {
                    return match ev {
                        window::Event::Closed | window::Event::CloseRequested => {
                            t.stop();
                            iced::exit()
                        }
                        window::Event::Resized(size) => self.update(Message::WindowResized(size)),
                        _ => {
                            if ev == window::Event::Focused {
                                t.focused = false;
                            }
                            self.update(Message::WindowEvent(ev))
                        }
                    };
                }
                if !t.is_window(id) {
                    return Task::none();
                }
                match ev {
                    window::Event::CloseRequested => return self.tools_update(Action::Close),
                    window::Event::Closed => t.stop(),
                    window::Event::Focused | window::Event::Unfocused => {
                        t.focused = ev == window::Event::Focused;
                        self.held_nav_key = None;
                        gamepad::WINDOW_FOCUSED
                            .store(t.focused || self.window_focused, Ordering::SeqCst);
                    }
                    _ => {}
                }
            }
            _ if t.window.is_none() => {}
            Action::Tick => {
                if t.page == Page::SteamTrace && t.capture.as_ref().is_some_and(|c| c.end.is_none())
                {
                    t.capture = events::capture(t.session, false);
                }
                if !t.paused && matches!(t.page, Page::Console | Page::Network) {
                    t.refresh()
                }
                #[cfg(feature = "profiling")]
                if let Some(p) = t.perf.as_mut() {
                    p.tick()
                }
            }
            Action::Page(p) => {
                t.reset_filters();
                t.switch(p);
            }
            Action::Query(s) => t.query = s.chars().take(80).collect(),
            Action::Job(s) => t.job = s.chars().filter(char::is_ascii_digit).take(10).collect(),
            Action::Op(s) => t.op = s.chars().filter(char::is_ascii_digit).take(20).collect(),
            Action::Clear => t.reset_filters(),
            Action::Select(key) => {
                if !t.selected.remove(&key) {
                    t.selected.insert(key);
                }
            }
            Action::Pause => {
                t.paused = !t.paused;
                if !t.paused {
                    t.refresh()
                }
            }
            Action::Copy => {
                let text = t.selection();
                if !text.is_empty() {
                    t.notice = Some(("Copied", "Copiato"));
                    return iced::clipboard::write(text);
                }
            }
            Action::Export => {
                let text = t.selection();
                if !text.is_empty() {
                    return support::export(text);
                }
            }
            Action::Inspect => {
                if t.checking {
                    return Task::none();
                }
                t.checking = true;
                let session = t.session;
                let cfg = self.config.steam.clone();
                let stores = self.config.stores.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || health::inspect(cfg, stores))
                            .await
                            .ok()
                    },
                    move |v| Message::Tools(Action::Health(session, v)),
                );
            }
            Action::Health(session, checks) if session == t.session => {
                t.checking = false;
                if let Some(h) = checks {
                    t.health = h;
                    t.checked_at = chrono::Local::now().format("%F %T").to_string();
                } else {
                    t.notice = Some(("Checks interrupted", "Verifiche interrotte"))
                }
            }
            Action::Pick(i) if i <= cases::LIVE => {
                t.case = i;
            }
            Action::Skip(i) if (cases::OFFLINE..cases::LIVE).contains(&i) => {
                if !t.skipped.remove(&i) {
                    t.skipped.insert(i);
                }
            }
            Action::Execute(plan) if !t.busy => {
                let plans = cases::selected(plan, &t.history);
                if plans.is_empty() {
                    t.notice = Some((
                        "No offline cases to rerun",
                        "Nessun test offline da ripetere",
                    ));
                    return Task::none();
                }
                let session = t.session;
                let client = t.client();
                t.busy = true;
                t.notice = None;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || cases::execute(session, plans, client))
                            .await
                            .ok()
                    },
                    move |result| Message::Tools(Action::Finished(session, result)),
                );
            }
            Action::Finished(session, runs) if session == t.session => {
                t.busy = false;
                if let Some(runs) = runs {
                    let first_failed = runs
                        .iter()
                        .find(|r| !r.passed)
                        .and_then(|r| cases::CASES.iter().position(|(id, ..)| r.case == *id));
                    for run in runs {
                        if run.case == cases::REUNION {
                            t.case = cases::LIVE
                        }
                        if let Some(pos) = t
                            .history
                            .iter()
                            .enumerate()
                            .rev()
                            .filter(|(_, r)| r.case == run.case)
                            .nth(1)
                            .map(|(i, _)| i)
                        {
                            t.history.remove(pos);
                        }
                        t.history.push(run);
                    }
                    if let Some(i) = first_failed {
                        t.case = i;
                    }
                } else {
                    t.notice = Some((
                        "Run interrupted. Previous results kept.",
                        "Test interrotto. Risultati precedenti conservati.",
                    ))
                }
            }
            Action::Watch { app, active } => {
                let mode = if active {
                    trace::Mode::Transfer
                } else {
                    trace::Mode::NextClick
                };
                let observer = t.observer.is_some() || crate::download_trace::tracing();
                if events::watch(t.session, mode, app, observer) {
                    t.replay = None;
                    t.switch(Page::SteamTrace);
                }
            }
            Action::EndWatch => {
                t.capture = events::capture(t.session, true);
                t.replay = None;
            }
            Action::ShowReplay(show) => {
                t.replay = show.then(trace::Capture::replay);
                t.switch(Page::SteamTrace);
            }
            Action::SaveTrace => {
                if let Some(trace) = t.trace_data() {
                    return support::export(trace.report(&t.client()));
                }
            }
            Action::Trace(op) => t.open_trace(op),
            _ => {}
        }
        Task::none()
    }
}

#[cfg(debug_assertions)]
pub(crate) mod smoke;
#[cfg(test)]
mod tests;
