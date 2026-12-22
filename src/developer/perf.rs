use crate::state::Message;
use iced::advanced::subscription::{self, Event, EventStream, Hasher, Recipe};
use iced::futures::{stream::BoxStream, StreamExt};
use iced::{window, Subscription};
use std::hash::Hash;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::{GetCurrentProcess, GetProcessTimes},
    },
};

fn sample() -> (Option<u64>, Option<u64>) {
    let ticks = |x: FILETIME| ((x.dwHighDateTime as u64) << 32) | x.dwLowDateTime as u64;
    // The pseudo-handle refers only to the current process. The output buffers
    // are stack-owned and the OS receives their exact structure sizes.
    unsafe {
        let handle = GetCurrentProcess();
        let mut mem: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let bytes = std::mem::size_of_val(&mem) as u32;
        let rss = (K32GetProcessMemoryInfo(handle, &mut mem, bytes) != 0)
            .then_some(mem.WorkingSetSize as u64);
        let mut a: FILETIME = std::mem::zeroed();
        let (mut b, mut kernel, mut user) = (a, a, a);
        let cpu = (GetProcessTimes(handle, &mut a, &mut b, &mut kernel, &mut user) != 0)
            .then_some(ticks(kernel) + ticks(user));
        (cpu, rss)
    }
}
#[derive(Default)]
struct Frames {
    count: usize,
    first: Option<Instant>,
    last: Option<Instant>,
}

// Sending a Message for each raw redraw makes iced redraw again. Accumulate
// only main-window samples here and display them on the existing one-second tick.
struct Observe {
    main: window::Id,
    frames: Arc<Mutex<Frames>>,
}
impl Recipe for Observe {
    type Output = Message;
    fn hash(&self, state: &mut Hasher) {
        std::any::TypeId::of::<Self>().hash(state);
        self.main.hash(state);
        Arc::as_ptr(&self.frames).hash(state);
    }
    fn stream(self: Box<Self>, input: EventStream) -> BoxStream<'static, Message> {
        input
            .filter_map(move |ev| {
                if let Event::Interaction {
                    window,
                    event: iced::Event::Window(window::Event::RedrawRequested(at)),
                    ..
                } = ev
                {
                    if window == self.main {
                        let mut frames = self.frames.lock().unwrap_or_else(|e| e.into_inner());
                        frames.first.get_or_insert(at);
                        frames.last = Some(at);
                        frames.count += 1;
                    }
                }
                iced::futures::future::ready(None)
            })
            .boxed()
    }
}

mod gpu;

#[derive(Default)]
pub struct Perf {
    gpu: Option<gpu::Sampler>,
    pub engine: Option<f64>,
    pub dedicated: Option<u64>,
    last: Option<(Instant, u64)>,
    frames: Arc<Mutex<Frames>>,
    pub cpu: Option<f64>,
    pub rss: Option<u64>,
    pub redraws: usize,
    pub interval: Option<f64>,
}

impl Perf {
    pub fn observe(&self, main: window::Id) -> Subscription<Message> {
        subscription::from_recipe(Observe {
            main,
            frames: self.frames.clone(),
        })
    }
    pub fn start(&mut self){
        self.gpu=gpu::Sampler::start();
        self.tick();
    }
    pub fn tick(&mut self) {
        if let Some(worker)=&self.gpu{
            (self.engine,self.dedicated)=worker.sample();
        }
        let now = Instant::now();
        let (ticks, rss) = sample();
        self.rss = rss;
        self.cpu = None;
        if let Some(cpu) = ticks {
            if let Some((then, old)) = self.last.replace((now, cpu)) {
                let delta = now.duration_since(then).as_secs_f64();
                let cores = std::thread::available_parallelism().map_or(1, usize::from) as f64;
                if delta > 0.0 {
                    self.cpu = Some(
                        (cpu.saturating_sub(old) as f64 / 100_000.0 / delta / cores).min(100.0),
                    )
                }
            }
        }
        let frames = std::mem::take(&mut *self.frames.lock().unwrap_or_else(|e| e.into_inner()));
        self.redraws = frames.count;
        self.interval = match (frames.first, frames.last) {
            (Some(start), Some(end)) if frames.count > 1 => Some(
                end.saturating_duration_since(start).as_secs_f64() * 1000.
                    / (frames.count - 1) as f64,
            ),
            _ => None,
        };
    }
}

#[test]
fn observing_redraws_never_requests_another_frame() {
    let main = window::Id::unique();
    let mut perf = Perf::default();
    let observer = subscription::into_recipes(perf.observe(main))
        .pop()
        .unwrap();
    let now = Instant::now();
    let events = [(main, 0), (window::Id::unique(), 8), (main, 16)]
        .into_iter()
        .map(move |(window, ms)| Event::Interaction {
            window,
            status: iced::event::Status::Ignored,
            event: iced::Event::Window(window::Event::RedrawRequested(
                now + std::time::Duration::from_millis(ms),
            )),
        });
    let count = observer
        .stream(iced::futures::stream::iter(events).boxed())
        .count();
    assert_eq!(iced::futures::executor::block_on(count), 0);
    perf.tick();
    assert_eq!(perf.redraws, 2);
    assert_eq!(perf.interval, Some(16.0));
    perf.tick();
    assert_eq!(perf.redraws, 0);
    assert_eq!(perf.interval, None);
}
