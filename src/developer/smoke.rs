//! Debug-only native lifecycle check. Bypasses profile, store, network and game initialization.
use super::*;
use std::sync::atomic::AtomicUsize;
use std::time::Instant;
static CLOSED: AtomicUsize = AtomicUsize::new(0);

struct Smoke {
    app: GameshelfApp,
    started: Instant,
    opened: Option<window::Id>,
    closing: Option<window::Id>,
    step: usize,
}

impl Smoke {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ClockTick => {
                assert!(
                    self.started.elapsed() < Duration::from_secs(30),
                    "Native window lifecycle timed out"
                );
                if self.closing.is_some() {
                    return Task::none();
                }
                if self.app.tools.window.is_none() {
                    self.step = 0;
                    return self.app.tools_update(Action::Open);
                }
                if self.opened.is_some() {
                    if let Some(page) = PAGES.get(self.step).copied() {
                        self.step += 1;
                        return self.app.tools_update(Action::Page(page));
                    }
                    if self.step == PAGES.len() {
                        self.step += 1;
                        return self.app.tools_update(Action::ShowReplay(true));
                    }
                    self.closing = self.opened.take();
                    return self.app.tools_update(Action::Close);
                }
            }
            Message::Tools(Action::Window(id, window::Event::Opened { .. }))
                if self.app.tools.is_window(id) =>
            {
                assert!(self.opened.replace(id).is_none());
            }
            Message::Tools(Action::Window(id, window::Event::Closed))
                if self.closing == Some(id) =>
            {
                self.closing = None;
                assert!(self.app.tools.window.is_none() && self.app.tools.observer.is_none());
                #[cfg(feature = "profiling")]
                assert!(self.app.tools.perf.is_none());
                let cycles = CLOSED.fetch_add(1, Ordering::Relaxed) + 1;
                println!("Closed native tools window {cycles}/10");
                if cycles >= 10 {
                    return iced::exit();
                }
            }
            Message::Tools(Action::Window(id, _)) if self.app.tools.main == Some(id) => {}
            Message::Tools(action) => return self.app.tools_update(action),
            _ => {}
        }
        Task::none()
    }
    fn view(&self, id: window::Id) -> iced::Element<'_, Message> {
        if self.app.tools.is_window(id) {
            self.app.window_view(id)
        } else {
            iced::widget::text("Fixture").into()
        }
    }
}
pub fn run() -> iced::Result {
    iced::daemon("Gameshelf lifecycle check", Smoke::update, Smoke::view)
        .subscription(|s| {
            Subscription::batch([
                window_events(),
                s.app.tools.subscription(),
                iced::time::every(Duration::from_millis(100)).map(|_| Message::ClockTick),
            ])
        })
        .run_with(|| {
            let mut app = crate::test_app();
            app.tools.enabled = true;
            app.tools.hidden_check = true;
            let (id, open) = window::open(window::Settings {
                visible: false,
                ..Default::default()
            });
            app.tools.main = Some(id);
            (
                Smoke {
                    app,
                    started: Instant::now(),
                    opened: None,
                    closing: None,
                    step: 0,
                },
                open.map(|_| Message::Noop),
            )
        })?;
    assert_eq!(CLOSED.load(Ordering::Relaxed), 10);
    Ok(())
}
