use crate::model::SoundPack;
use std::f32::consts::TAU;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Media::Audio::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutUnprepareHeader, waveOutWrite,
    CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVERR_STILLPLAYING,
};

#[derive(Debug, Clone, Copy)]
pub enum UiSound {
    Move,
    Shelf,
    Confirm,
    Back,
    Launch,
    Achievement,
}

const SAMPLE_RATE: usize = 44_100;
const BLOCK_FRAMES: usize = 1024;
const PENTA: [i32; 5] = [0, 2, 4, 7, 9];
const AERO_ROOT_HZ: f32 = 1046.50; // C6 (warmer, calmer root pitch)
const TRIM: f32 = 0.14;

fn deg_freq(n: i32, octave: i32) -> f32 {
    let o = n.div_euclid(5);
    let idx = n.rem_euclid(5) as usize;
    let semitones = PENTA[idx] + 12 * (o + octave);
    AERO_ROOT_HZ * 2.0_f32.powf(semitones as f32 / 12.0)
}

#[derive(Clone)]
struct Voice {
    delay_samples: usize,
    elapsed_samples: usize,
    total_samples: usize,
    attack_samples: usize,
    decay_tau: f32,
    base_freq: f32,
    thump: f32,
    partials: [(f32, f32, f32); 3],
    phases: [f32; 3],
    gain: f32,
    pan_l: f32,
    pan_r: f32,
    verb: f32,
    lp_state: f32,
    lp_coef: f32,
    sub_phase: f32,
    sub_gain: f32,
}

impl Voice {
    fn new(
        freq: f32,
        dur_s: f32,
        delay_s: f32,
        gain: f32,
        pan: f32,
        attack_s: f32,
        bright_hz: f32,
        verb: f32,
        sub_gain: f32,
    ) -> Self {
        let p = pan.clamp(-1.0, 1.0);
        let angle = (p + 1.0) * 0.25 * std::f32::consts::PI;
        let rc = 1.0 / (TAU * bright_hz.max(300.0));
        let dt = 1.0 / SAMPLE_RATE as f32;
        Self {
            delay_samples: (delay_s.max(0.0) * SAMPLE_RATE as f32) as usize,
            elapsed_samples: 0,
            total_samples: ((dur_s + 0.15) * SAMPLE_RATE as f32) as usize,
            attack_samples: ((attack_s.max(0.002)) * SAMPLE_RATE as f32) as usize,
            decay_tau: (dur_s / 4.2).max(0.025) * SAMPLE_RATE as f32,
            base_freq: freq,
            thump: 1.015,
            partials: [(1.0, 1.0, 1.0), (2.0, 0.12, 0.5), (3.01, 0.04, 0.35)],
            phases: [0.0; 3],
            gain,
            pan_l: angle.cos(),
            pan_r: angle.sin(),
            verb,
            lp_state: 0.0,
            lp_coef: dt / (rc + dt),
            sub_phase: 0.0,
            sub_gain,
        }
    }

    fn render_sample(&mut self) -> (f32, f32, f32) {
        if self.delay_samples > 0 {
            self.delay_samples -= 1;
            return (0.0, 0.0, 0.0);
        }
        if self.elapsed_samples >= self.total_samples {
            return (0.0, 0.0, 0.0);
        }

        let t_samples = self.elapsed_samples as f32;
        let env = if self.elapsed_samples < self.attack_samples {
            t_samples / self.attack_samples.max(1) as f32
        } else {
            (-((self.elapsed_samples - self.attack_samples) as f32) / self.decay_tau).exp()
        };

        // Fast onset pitch drop for tactile physical feel (from sound.js)
        let glide = (-t_samples / (0.018 * SAMPLE_RATE as f32)).exp();
        let f_inst = self.base_freq * (1.0 + (self.thump - 1.0) * glide);

        let mut sum = 0.0_f32;
        for (i, &(ratio, amp, _dm)) in self.partials.iter().enumerate() {
            let f = f_inst * ratio;
            if f < 18_000.0 {
                self.phases[i] = (self.phases[i] + TAU * f / SAMPLE_RATE as f32) % TAU;
                sum += self.phases[i].sin() * amp;
            }
        }
        self.lp_state += (sum - self.lp_state) * self.lp_coef;
        let mut dry = self.lp_state * env * self.gain;

        if self.sub_gain > 0.001 {
            self.sub_phase =
                (self.sub_phase + TAU * (self.base_freq * 0.5) / SAMPLE_RATE as f32) % TAU;
            dry += self.sub_phase.sin() * env * self.gain * self.sub_gain;
        }

        self.elapsed_samples += 1;
        let wet = dry * self.verb;
        (dry * self.pan_l, dry * self.pan_r, wet)
    }

    fn is_done(&self) -> bool {
        self.delay_samples == 0 && self.elapsed_samples >= self.total_samples
    }
}

#[derive(Clone)]
struct AirBurst {
    delay_samples: usize,
    elapsed_samples: usize,
    total_samples: usize,
    attack_samples: usize,
    decay_tau: f32,
    freq_start: f32,
    freq_end: f32,
    gain: f32,
    pan_l: f32,
    pan_r: f32,
    verb: f32,
    rng_state: u32,
    bp_low: f32,
    bp_band: f32,
}

impl AirBurst {
    fn new(
        dur_s: f32,
        delay_s: f32,
        freq_start: f32,
        freq_end: f32,
        gain: f32,
        pan: f32,
        attack_s: f32,
        verb: f32,
        seed: u32,
    ) -> Self {
        let p = pan.clamp(-1.0, 1.0);
        let angle = (p + 1.0) * 0.25 * std::f32::consts::PI;
        Self {
            delay_samples: (delay_s.max(0.0) * SAMPLE_RATE as f32) as usize,
            elapsed_samples: 0,
            total_samples: (dur_s * SAMPLE_RATE as f32) as usize,
            attack_samples: (attack_s.max(0.003) * SAMPLE_RATE as f32) as usize,
            decay_tau: (dur_s / 3.2).max(0.03) * SAMPLE_RATE as f32,
            freq_start,
            freq_end,
            gain,
            pan_l: angle.cos(),
            pan_r: angle.sin(),
            verb,
            rng_state: seed ^ 0x9E37_79B9,
            bp_low: 0.0,
            bp_band: 0.0,
        }
    }

    fn render_sample(&mut self) -> (f32, f32, f32) {
        if self.delay_samples > 0 {
            self.delay_samples -= 1;
            return (0.0, 0.0, 0.0);
        }
        if self.elapsed_samples >= self.total_samples {
            return (0.0, 0.0, 0.0);
        }

        // Fast xorshift noise shaped with SVF bandpass sweep
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        let white = ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0;

        let t = self.elapsed_samples as f32 / self.total_samples.max(1) as f32;
        let fc = self.freq_start * (self.freq_end / self.freq_start.max(80.0)).powf(t);
        let f_svf = (2.0 * (std::f32::consts::PI * fc / SAMPLE_RATE as f32).sin()).clamp(0.01, 0.85);
        let q = 0.65_f32;
        let high = white - self.bp_low - q * self.bp_band;
        self.bp_band += f_svf * high;
        self.bp_low += f_svf * self.bp_band;

        let env = if self.elapsed_samples < self.attack_samples {
            self.elapsed_samples as f32 / self.attack_samples.max(1) as f32
        } else {
            (-((self.elapsed_samples - self.attack_samples) as f32) / self.decay_tau).exp()
        };
        let dry = self.bp_band * env * self.gain;
        self.elapsed_samples += 1;
        let wet = dry * self.verb;
        (dry * self.pan_l, dry * self.pan_r, wet)
    }

    fn is_done(&self) -> bool {
        self.delay_samples == 0 && self.elapsed_samples >= self.total_samples
    }
}

struct SharedState {
    voices: Vec<Voice>,
    airs: Vec<AirBurst>,
    master_vol: f32,
    pack: SoundPack,
    last_tick: Instant,
    tick_run: i32,
    tick_seed: u32,
    tail_frames_left: usize,
}

struct AudioController {
    state: Arc<(Mutex<SharedState>, Condvar)>,
}

static CONTROLLER: OnceLock<AudioController> = OnceLock::new();

struct PlateReverb {
    tap_buf: Vec<f32>,
    tap_pos: usize,
    tank_l: Vec<f32>,
    tank_r: Vec<f32>,
    pos_l: usize,
    pos_r: usize,
    lp_l: f32,
    lp_r: f32,
}

impl PlateReverb {
    fn new() -> Self {
        Self {
            tap_buf: vec![0.0; 4096],
            tap_pos: 0,
            tank_l: vec![0.0; 2951], // ~67 ms
            tank_r: vec![0.0; 3923], // ~89 ms
            pos_l: 0,
            pos_r: 0,
            lp_l: 0.0,
            lp_r: 0.0,
        }
    }

    fn process(&mut self, input: f32) -> (f32, f32) {
        self.tap_buf[self.tap_pos] = input;
        let read_tap = |ms: usize, pos: usize, buf: &[f32]| -> f32 {
            let off = (ms * SAMPLE_RATE) / 1000;
            let idx = (pos + buf.len() - off.min(buf.len() - 1)) % buf.len();
            buf[idx]
        };

        // Boxshelf early reflection taps: [11, 19, 29, 41] ms panned L/R
        let er_l = 0.42 * read_tap(11, self.tap_pos, &self.tap_buf)
            + 0.26 * read_tap(29, self.tap_pos, &self.tap_buf);
        let er_r = 0.34 * read_tap(19, self.tap_pos, &self.tap_buf)
            + 0.20 * read_tap(41, self.tap_pos, &self.tap_buf);
        self.tap_pos = (self.tap_pos + 1) % self.tap_buf.len();

        let dl_out = self.tank_l[self.pos_l];
        let dr_out = self.tank_r[self.pos_r];
        self.lp_l += (dl_out - self.lp_l) * 0.42;
        self.lp_r += (dr_out - self.lp_r) * 0.42;

        self.tank_l[self.pos_l] = input * 0.55 + self.lp_r * 0.62;
        self.tank_r[self.pos_r] = input * 0.55 + self.lp_l * 0.62;
        self.pos_l = (self.pos_l + 1) % self.tank_l.len();
        self.pos_r = (self.pos_r + 1) % self.tank_r.len();

        (er_l * 0.35 + self.lp_l * 0.48, er_r * 0.35 + self.lp_r * 0.48)
    }
}

fn spawn_audio_worker() -> AudioController {
    let pair = Arc::new((
        Mutex::new(SharedState {
            voices: Vec::with_capacity(16),
            airs: Vec::with_capacity(8),
            master_vol: 0.7,
            pack: SoundPack::Aero,
            last_tick: Instant::now() - Duration::from_secs(2),
            tick_run: 0,
            tick_seed: 1,
            tail_frames_left: 0,
        }),
        Condvar::new(),
    ));

    let pair_bg = pair.clone();
    let _ = std::thread::Builder::new()
        .name("gameshelf-aero-audio".to_string())
        .spawn(move || {
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 2,
                nSamplesPerSec: SAMPLE_RATE as u32,
                nAvgBytesPerSec: (SAMPLE_RATE * 4) as u32,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut hwo: HWAVEOUT = std::ptr::null_mut();
            let res = unsafe {
                waveOutOpen(
                    &mut hwo,
                    WAVE_MAPPER,
                    &fmt,
                    0,
                    0,
                    CALLBACK_NULL,
                )
            };
            if res != 0 || hwo.is_null() {
                return;
            }

            let mut bufs: [Vec<i16>; 3] = [
                vec![0; BLOCK_FRAMES * 2],
                vec![0; BLOCK_FRAMES * 2],
                vec![0; BLOCK_FRAMES * 2],
            ];
            let mut hdrs: [WAVEHDR; 3] = unsafe { std::mem::zeroed() };
            for i in 0..3 {
                hdrs[i].lpData = bufs[i].as_mut_ptr() as *mut u8;
                hdrs[i].dwBufferLength = (BLOCK_FRAMES * 4) as u32;

            }

            let mut reverb = PlateReverb::new();
            let (lock, cvar) = &*pair_bg;
            let mut cur_buf = 0usize;
            let mut prepared = [false; 3];

            loop {
                {
                    let mut st = lock.lock().unwrap();
                    while st.voices.is_empty() && st.airs.is_empty() && st.tail_frames_left == 0 {
                        st = cvar.wait(st).unwrap();
                    }
                }

                // Ask the driver before reusing a buffer. Reading dwFlags in a
                // tight loop can reuse a stale value while WinMM owns the header.
                if prepared[cur_buf] {
                    loop {
                        let status = unsafe {
                            waveOutUnprepareHeader(
                                hwo, std::ptr::addr_of_mut!(hdrs[cur_buf]),
                                std::mem::size_of::<WAVEHDR>() as u32,
                            )
                        };
                        if status == 0 { break; }
                        if status != WAVERR_STILLPLAYING {
                            // Fail closed without freeing buffers still held by WinMM.
                            unsafe { windows_sys::Win32::Media::Audio::waveOutReset(hwo); }
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(4));
                    }
                }

                {
                    let mut st = lock.lock().unwrap();
                    let vol = st.master_vol;
                    let buf = &mut bufs[cur_buf];

                    for frame in 0..BLOCK_FRAMES {
                        let mut dl = 0.0_f32;
                        let mut dr = 0.0_f32;
                        let mut wet_in = 0.0_f32;

                        for v in &mut st.voices {
                            let (l, r, w) = v.render_sample();
                            dl += l;
                            dr += r;
                            wet_in += w;
                        }
                        for a in &mut st.airs {
                            let (l, r, w) = a.render_sample();
                            dl += l;
                            dr += r;
                            wet_in += w;
                        }

                        let (vl, vr) = reverb.process(wet_in);
                        let out_l = ((dl + vl) * TRIM * vol * 1.15).tanh();
                        let out_r = ((dr + vr) * TRIM * vol * 1.15).tanh();
                        buf[frame * 2] = (out_l * i16::MAX as f32) as i16;
                        buf[frame * 2 + 1] = (out_r * i16::MAX as f32) as i16;
                    }

                    st.voices.retain(|v| !v.is_done());
                    st.airs.retain(|a| !a.is_done());
                    if st.voices.is_empty() && st.airs.is_empty() {
                        st.tail_frames_left = st.tail_frames_left.saturating_sub(BLOCK_FRAMES);
                    }
                }

                hdrs[cur_buf].dwFlags = 0;
                unsafe {
                    prepared[cur_buf] = waveOutPrepareHeader(
                        hwo,
                        &mut hdrs[cur_buf],
                        std::mem::size_of::<WAVEHDR>() as u32,
                    ) == 0;
                    if !prepared[cur_buf] {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    waveOutWrite(
                        hwo,
                        &mut hdrs[cur_buf],
                        std::mem::size_of::<WAVEHDR>() as u32,
                    );
                }
                cur_buf = (cur_buf + 1) % 3;
            }

            #[allow(unreachable_code)]
            unsafe {
                waveOutClose(hwo);
            }
        });

    AudioController { state: pair }
}

pub fn set_sound_pack(pack: SoundPack) {
    let ctrl = CONTROLLER.get_or_init(spawn_audio_worker);
    if let Ok(mut st) = ctrl.state.0.lock() {
        st.pack = pack;
    }
}

pub fn play(sound: UiSound, enabled: bool, volume: f32) {
    play_pack(sound, None, enabled, volume);
}

pub fn play_pack(sound: UiSound, pack_override: Option<SoundPack>, enabled: bool, volume: f32) {
    if !enabled || volume <= 0.01 {
        return;
    }
    let ctrl = CONTROLLER.get_or_init(spawn_audio_worker);
    let (lock, cvar) = &*ctrl.state;
    let Ok(mut st) = lock.lock() else {
        return;
    };
    if let Some(p) = pack_override {
        st.pack = p;
    }
    let pack = st.pack;
    st.master_vol = volume.clamp(0.0, 1.0);
    st.tick_seed = st.tick_seed.wrapping_add(1);
    let seed = st.tick_seed;

    // Keep voice count bounded cleanly during rapid key hold
    if st.voices.len() > 20 {
        st.voices.drain(0..6);
    }

    let (pitch_mul, dur_mul, verb_mul, air_mul, gain_mul) = match pack {
        SoundPack::Aero => (1.0, 1.0, 1.0, 1.0, 1.0),
        SoundPack::Console => (0.76, 0.72, 0.52, 0.35, 1.08),
        SoundPack::Minimal => (0.90, 0.42, 0.18, 0.15, 0.78),
        SoundPack::Retro => (1.26, 0.55, 0.10, 0.0, 0.92),
    };

    let push_pack_voice = |st: &mut SharedState,
                           freq: f32,
                           dur_s: f32,
                           delay_s: f32,
                           gain: f32,
                           pan: f32,
                           attack_s: f32,
                           bright_hz: f32,
                           verb: f32,
                           sub_gain: f32| {
        let mut v = Voice::new(
            freq * pitch_mul,
            (dur_s * dur_mul).max(0.045),
            delay_s,
            gain * gain_mul,
            pan,
            attack_s,
            match pack {
                SoundPack::Retro => bright_hz.max(11500.0),
                SoundPack::Minimal => bright_hz.min(3600.0),
                _ => bright_hz,
            },
            (verb * verb_mul).clamp(0.0, 0.95),
            sub_gain,
        );
        if pack == SoundPack::Retro {
            v.partials = [(1.0, 1.0, 1.0), (3.0, 0.36, 0.2), (5.0, 0.20, 0.15)];
            v.thump = 1.0;
        } else if pack == SoundPack::Console {
            v.thump = 1.045;
        }
        st.voices.push(v);
    };

    match sound {
        UiSound::Move => {
            let now = Instant::now();
            let elapsed = now.duration_since(st.last_tick);
            if elapsed < Duration::from_millis(280) {
                st.tick_run = (st.tick_run + 1).min(15);
            } else if elapsed < Duration::from_millis(700) {
                st.tick_run = (st.tick_run - 1).max(0);
            } else {
                st.tick_run = 0;
            }
            st.last_tick = now;
            let deg = (st.tick_run / 4).min(3);
            let pan = ((seed % 5) as f32 - 2.0) * 0.08;
            push_pack_voice(
                &mut st,
                deg_freq(deg, 0),
                0.28,
                0.0,
                0.42,
                pan,
                0.012,
                9000.0,
                0.70,
                0.0,
            );
            if air_mul > 0.01 {
                st.airs.push(AirBurst::new(
                    0.18 * dur_mul,
                    0.0,
                    2200.0,
                    1200.0,
                    0.07 * air_mul,
                    pan,
                    0.014,
                    0.55 * verb_mul,
                    seed,
                ));
            }
        }
        UiSound::Shelf => {
            if air_mul > 0.01 {
                st.airs.push(AirBurst::new(
                    0.48 * dur_mul,
                    0.0,
                    900.0,
                    4200.0,
                    0.16 * air_mul,
                    0.0,
                    0.10,
                    0.70 * verb_mul,
                    seed,
                ));
            }
            push_pack_voice(
                &mut st,
                deg_freq(0, 0),
                0.48,
                0.04,
                0.30,
                -0.22,
                0.028,
                8000.0,
                0.72,
                0.0,
            );
            push_pack_voice(
                &mut st,
                deg_freq(4, 0),
                0.56,
                0.14,
                0.24,
                0.22,
                0.036,
                8200.0,
                0.75,
                0.0,
            );
        }
        UiSound::Confirm => {
            push_pack_voice(
                &mut st,
                deg_freq(2, 0),
                0.26,
                0.0,
                0.38,
                -0.05,
                0.009,
                9000.0,
                0.68,
                0.0,
            );
            push_pack_voice(
                &mut st,
                deg_freq(4, 0),
                0.42,
                0.055,
                0.32,
                0.16,
                0.018,
                9200.0,
                0.74,
                0.0,
            );
        }
        UiSound::Back => {
            push_pack_voice(
                &mut st,
                deg_freq(2, 0),
                0.20,
                0.0,
                0.34,
                0.05,
                0.008,
                4000.0,
                0.62,
                0.0,
            );
            push_pack_voice(
                &mut st,
                deg_freq(-1, 0),
                0.36,
                0.055,
                0.26,
                -0.16,
                0.014,
                2600.0,
                0.66,
                0.0,
            );
        }
        UiSound::Launch => {
            push_pack_voice(
                &mut st,
                deg_freq(0, 0),
                0.85,
                0.0,
                0.40,
                -0.08,
                0.020,
                8500.0,
                0.80,
                0.25,
            );
            push_pack_voice(
                &mut st,
                deg_freq(4, 0),
                1.05,
                0.18,
                0.34,
                0.20,
                0.045,
                8800.0,
                0.85,
                0.20,
            );
            if air_mul > 0.01 {
                st.airs.push(AirBurst::new(
                    0.95 * dur_mul,
                    0.04,
                    1400.0,
                    6200.0,
                    0.16 * air_mul,
                    0.0,
                    0.35,
                    0.80 * verb_mul,
                    seed,
                ));
            }
        }
        UiSound::Achievement => {
            push_pack_voice(
                &mut st,
                deg_freq(0, 0),
                0.45,
                0.0,
                0.38,
                -0.18,
                0.012,
                9200.0,
                0.76,
                0.12,
            );
            push_pack_voice(
                &mut st,
                deg_freq(2, 0),
                0.52,
                0.09,
                0.36,
                0.04,
                0.014,
                9600.0,
                0.78,
                0.08,
            );
            push_pack_voice(
                &mut st,
                deg_freq(5, 0),
                0.82,
                0.18,
                0.40,
                0.20,
                0.018,
                10200.0,
                0.84,
                0.10,
            );
        }
    }

    st.tail_frames_left = SAMPLE_RATE * 2; // let stereo plate reverb tail ring naturally before sleeping
    cvar.notify_one();
}
