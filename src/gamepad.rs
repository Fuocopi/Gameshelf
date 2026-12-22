use crate::launcher;
use crate::model::{ControllerBrand, ControllerRemapPreset};
use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Repeat, Replay, Ticks};
use gilrs::{Axis, Button, Event, EventType, Gilrs};
use iced::futures::stream;
use iced::Subscription;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::time::{Duration, Instant};

pub static COVER_CROP_MODE: AtomicBool = AtomicBool::new(false);
pub static NINTENDO_SWAP_AB: AtomicBool = AtomicBool::new(false);
pub static WINDOW_FOCUSED: AtomicBool = AtomicBool::new(true);
pub static NOW_PLAYING_ACTIVE: AtomicBool = AtomicBool::new(false);
static STICK_DEADZONE_MILLIS: AtomicU32 = AtomicU32::new(350);
static REMAP_PRESET: AtomicU8 = AtomicU8::new(0);
static RUMBLE_ENABLED: AtomicBool = AtomicBool::new(true);
static RUMBLE_TEST_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn set_stick_deadzone_pct(pct: u8) {
    let clamped = pct.clamp(15, 75) as u32;
    STICK_DEADZONE_MILLIS.store(clamped * 10, Ordering::Relaxed);
}

pub fn set_remap_preset(preset: ControllerRemapPreset) {
    let code = match preset {
        ControllerRemapPreset::Standard => 0,
        ControllerRemapPreset::SwapXY => 1,
        ControllerRemapPreset::SwapLbRb => 2,
    };
    REMAP_PRESET.store(code, Ordering::Relaxed);
}

pub fn set_rumble_enabled(enabled: bool) {
    RUMBLE_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn request_rumble_test() {
    RUMBLE_TEST_REQUESTED.store(true, Ordering::Relaxed);
}

#[derive(Debug, Clone)]
pub enum GamepadMsg {
    BrandDetected(ControllerBrand, String),
    ConnectionChanged(bool),
    Nav(NavButton),
    StickZoom(f32),
    QuitComboTriggered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavButton {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    PrevTab,
    NextTab,
    View,
    Menu,
    ActionX,
    ActionY,
    Feedback,
    UpdateCheck,
    Downloads,
}

pub fn detect_brand_info(
    vendor_id: Option<u16>,
    _product_id: Option<u16>,
    name: &str,
    os_name: &str,
) -> ControllerBrand {
    match vendor_id {
        Some(0x054C) => return ControllerBrand::PlayStation, // Sony (DualShock 3/4, DualSense, Edge)
        Some(0x057E) => return ControllerBrand::Nintendo,    // Nintendo (Switch Pro, Joy-Con, GC/NSO)
        Some(0x045E) | Some(0x28DE) => return ControllerBrand::Xbox, // Microsoft Xbox & Valve Steam Deck
        _ => {}
    }

    let combined = format!("{name} {os_name}").to_ascii_lowercase();
    if combined.contains("playstation")
        || combined.contains("dualsense")
        || combined.contains("dualshock")
        || combined.contains("sony")
        || combined.contains("ps5")
        || combined.contains("ps4")
        || combined.contains("ps3")
        || combined.contains("wireless controller")
        || combined.contains("scuf")
        || combined.contains("nacon")
        || combined.contains("054c")
    {
        ControllerBrand::PlayStation
    } else if combined.contains("nintendo")
        || combined.contains("switch")
        || combined.contains("pro controller")
        || combined.contains("joy-con")
        || combined.contains("joycon")
        || combined.contains("gamecube")
        || combined.contains("057e")
        || combined.contains("8bitdo sn30")
        || combined.contains("8bitdo pro 2")
    {
        ControllerBrand::Nintendo
    } else if combined.contains("xbox")
        || combined.contains("xinput")
        || combined.contains("x-box")
        || combined.contains("045e")
        || combined.contains("steam deck")
        || combined.contains("valve")
        || combined.contains("gamesir")
        || combined.contains("flydigi")
        || combined.contains("gulikit")
        || combined.contains("razer wolverine")
        || combined.contains("pdp")
    {
        ControllerBrand::Xbox
    } else {
        ControllerBrand::Generic
    }
}

fn gamepad_display_name(gp: &gilrs::Gamepad<'_>) -> String {
    let n = gp.name().trim();
    if !n.is_empty() && !n.eq_ignore_ascii_case("unknown") {
        n.to_string()
    } else {
        let o = gp.os_name().trim();
        if o.is_empty() {
            "Controller".to_string()
        } else {
            o.to_string()
        }
    }
}

pub fn subscription() -> Subscription<GamepadMsg> {
    Subscription::run(|| {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<GamepadMsg>();
        let _ = std::thread::Builder::new()
            .name("gameshelf-gamepad".to_string())
            .spawn(move || {
                let Ok(mut gilrs) = Gilrs::new() else {
                    return;
                };

                let mut active_connected = false;
                let mut last_brand: Option<ControllerBrand> = None;
                let mut last_name = String::new();
                for (_id, gp) in gilrs.gamepads() {
                    if gp.is_connected() {
                        active_connected = true;
                        let brand = detect_brand_info(
                            gp.vendor_id(),
                            gp.product_id(),
                            gp.name(),
                            gp.os_name(),
                        );
                        let disp = gamepad_display_name(&gp);
                        last_brand = Some(brand);
                        last_name = disp.clone();
                        let _ = tx.send(GamepadMsg::BrandDetected(brand, disp));
                        let _ = tx.send(GamepadMsg::ConnectionChanged(true));
                        break;
                    }
                }

                let mut stick_x: f32 = 0.0;
                let mut stick_y: f32 = 0.0;
                let mut r_stick_y: f32 = 0.0;
                let mut last_zoom_sent = Instant::now();
                let mut dpad_dir: Option<NavButton> = None;
                let mut held_dir: Option<NavButton> = None;
                let mut hold_started = Instant::now();
                let mut next_repeat = Instant::now();
                let mut l3_r3_since: Option<Instant> = None;

                loop {
                    let sleeping = launcher::SLEEPING_FLAG.load(Ordering::Relaxed);
                    let nav_allowed = !sleeping
                        || (NOW_PLAYING_ACTIVE.load(Ordering::Relaxed)
                            && WINDOW_FOCUSED.load(Ordering::Relaxed));
                    while let Some(Event { id, event, .. }) = gilrs.next_event() {
                        let gp = gilrs.gamepad(id);
                        let cur_brand = detect_brand_info(
                            gp.vendor_id(),
                            gp.product_id(),
                            gp.name(),
                            gp.os_name(),
                        );
                        match event {
                            EventType::Connected => {
                                active_connected = true;
                                let disp = gamepad_display_name(&gp);
                                last_brand = Some(cur_brand);
                                last_name = disp.clone();
                                let _ = tx.send(GamepadMsg::BrandDetected(cur_brand, disp));
                                let _ = tx.send(GamepadMsg::ConnectionChanged(true));
                            }
                            EventType::Disconnected => {
                                let still_any = gilrs.gamepads().any(|(_, g)| g.is_connected());
                                if still_any != active_connected {
                                    active_connected = still_any;
                                    let _ = tx.send(GamepadMsg::ConnectionChanged(still_any));
                                }
                            }
                            EventType::ButtonPressed(btn, _) if nav_allowed => {
                                let disp = gamepad_display_name(&gp);
                                if last_brand != Some(cur_brand) || last_name != disp {
                                    last_brand = Some(cur_brand);
                                    last_name = disp.clone();
                                    let _ = tx.send(GamepadMsg::BrandDetected(cur_brand, disp));
                                }
                                let swap_nin = cur_brand == ControllerBrand::Nintendo
                                    && NINTENDO_SWAP_AB.load(Ordering::Relaxed);
                                match btn {
                                    Button::DPadUp => dpad_dir = Some(NavButton::Up),
                                    Button::DPadDown => dpad_dir = Some(NavButton::Down),
                                    Button::DPadLeft => dpad_dir = Some(NavButton::Left),
                                    Button::DPadRight => dpad_dir = Some(NavButton::Right),
                                    Button::South => {
                                        let nav = if swap_nin {
                                            NavButton::Back
                                        } else {
                                            NavButton::Confirm
                                        };
                                        let _ = tx.send(GamepadMsg::Nav(nav));
                                    }
                                    Button::East => {
                                        let nav = if swap_nin {
                                            NavButton::Confirm
                                        } else {
                                            NavButton::Back
                                        };
                                        let _ = tx.send(GamepadMsg::Nav(nav));
                                    }
                                    Button::West => {
                                        let nav = if REMAP_PRESET.load(Ordering::Relaxed) == 1 {
                                            NavButton::ActionY
                                        } else {
                                            NavButton::ActionX
                                        };
                                        let _ = tx.send(GamepadMsg::Nav(nav));
                                    }
                                    Button::North => {
                                        let nav = if REMAP_PRESET.load(Ordering::Relaxed) == 1 {
                                            NavButton::ActionX
                                        } else {
                                            NavButton::ActionY
                                        };
                                        let _ = tx.send(GamepadMsg::Nav(nav));
                                    }
                                    Button::LeftTrigger2 if WINDOW_FOCUSED.load(Ordering::Relaxed) => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::Downloads));
                                    }
                                    Button::LeftTrigger => {
                                        let nav = if REMAP_PRESET.load(Ordering::Relaxed) == 2 {
                                            NavButton::NextTab
                                        } else {
                                            NavButton::PrevTab
                                        };
                                        let _ = tx.send(GamepadMsg::Nav(nav));
                                    }
                                    Button::RightTrigger => {
                                        let nav = if REMAP_PRESET.load(Ordering::Relaxed) == 2 {
                                            NavButton::PrevTab
                                        } else {
                                            NavButton::NextTab
                                        };
                                        let _ = tx.send(GamepadMsg::Nav(nav));
                                    }
                                    Button::Select => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::View));
                                    }
                                    Button::Start => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::Menu));
                                    }
                                    Button::RightThumb => {
                                        if !gp.is_pressed(Button::LeftThumb) {
                                            let _ = tx.send(GamepadMsg::Nav(NavButton::Feedback));
                                        }
                                    }
                                    Button::LeftThumb => {
                                        if !gp.is_pressed(Button::RightThumb) {
                                            let _ = tx.send(GamepadMsg::Nav(NavButton::UpdateCheck));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            EventType::ButtonReleased(btn, _) => {
                                let released = match btn {
                                    Button::DPadUp => Some(NavButton::Up),
                                    Button::DPadDown => Some(NavButton::Down),
                                    Button::DPadLeft => Some(NavButton::Left),
                                    Button::DPadRight => Some(NavButton::Right),
                                    _ => None,
                                };
                                if dpad_dir == released && released.is_some() {
                                    dpad_dir = None;
                                }
                            }
                            EventType::AxisChanged(Axis::LeftStickX, v, _) => {
                                if nav_allowed && v.abs() > 0.45 {
                                    let disp = gamepad_display_name(&gp);
                                    if last_brand != Some(cur_brand) || last_name != disp {
                                        last_brand = Some(cur_brand);
                                        last_name = disp.clone();
                                        let _ = tx.send(GamepadMsg::BrandDetected(cur_brand, disp));
                                    }
                                }
                                stick_x = v;
                            }
                            EventType::AxisChanged(Axis::LeftStickY, v, _) => {
                                if nav_allowed && v.abs() > 0.45 {
                                    let disp = gamepad_display_name(&gp);
                                    if last_brand != Some(cur_brand) || last_name != disp {
                                        last_brand = Some(cur_brand);
                                        last_name = disp.clone();
                                        let _ = tx.send(GamepadMsg::BrandDetected(cur_brand, disp));
                                    }
                                }
                                stick_y = v;
                            }
                            EventType::AxisChanged(Axis::RightStickY, v, _) => r_stick_y = v,
                            _ => {}
                        }
                    }

                    // Check L3+R3 hold while a game is running
                    if sleeping && launcher::ACTIVE_GAME_PID.load(Ordering::Relaxed) != 0 {
                        let combo_held = gilrs.gamepads().any(|(_, gp)| {
                            gp.is_connected()
                                && gp.is_pressed(Button::LeftThumb)
                                && gp.is_pressed(Button::RightThumb)
                        });
                        if combo_held {
                            let start = l3_r3_since.get_or_insert_with(Instant::now);
                            if start.elapsed() >= Duration::from_millis(1200) {
                                l3_r3_since = None;
                                let _ = tx.send(GamepadMsg::QuitComboTriggered);
                            }
                        } else {
                            l3_r3_since = None;
                        }
                        if !nav_allowed {
                            std::thread::sleep(Duration::from_millis(60));
                            continue;
                        }
                    } else if !nav_allowed {
                        std::thread::sleep(Duration::from_millis(150));
                        continue;
                    }

                    // Controller sticks -> Zoom strictly when Cover Framing mode is active
                    let crop_mode = COVER_CROP_MODE.load(Ordering::Relaxed);
                    if crop_mode {
                        let zoom_axis = if r_stick_y.abs() >= stick_y.abs() {
                            r_stick_y
                        } else {
                            stick_y
                        };
                        if zoom_axis.abs() > 0.28
                            && last_zoom_sent.elapsed() >= Duration::from_millis(36)
                        {
                            last_zoom_sent = Instant::now();
                            let _ = tx.send(GamepadMsg::StickZoom(zoom_axis * 0.06));
                        }
                    }

                    // Trigger a short rumble pulse when requested in Settings -> Controller
                    if RUMBLE_TEST_REQUESTED.swap(false, Ordering::Relaxed)
                        && RUMBLE_ENABLED.load(Ordering::Relaxed)
                    {
                        let targets: Vec<gilrs::GamepadId> = gilrs
                            .gamepads()
                            .filter(|(_, g)| g.is_connected() && g.is_ff_supported())
                            .map(|(id, _)| id)
                            .collect();
                        if !targets.is_empty() {
                            let dur = Ticks::from_ms(220);
                            if let Ok(eff) = EffectBuilder::new()
                                .add_effect(BaseEffect {
                                    kind: BaseEffectType::Weak { magnitude: 36_000 },
                                    scheduling: Replay {
                                        after: Ticks::from_ms(0),
                                        play_for: dur,
                                        with_delay: Ticks::from_ms(0),
                                    },
                                    envelope: Default::default(),
                                })
                                .repeat(Repeat::For(dur))
                                .gamepads(&targets)
                                .finish(&mut gilrs)
                            {
                                let _ = eff.play();
                            }
                        }
                    }

                    // Unified fast accelerating directional repeat (D-pad + Left Stick; D-pad only in crop mode so stick zooms cleanly)
                    let dead = (STICK_DEADZONE_MILLIS.load(Ordering::Relaxed) as f32) / 1000.0;
                    let stick_dir = if crop_mode {
                        None
                    } else if stick_x.abs() > stick_y.abs() {
                        if stick_x > dead {
                            Some(NavButton::Right)
                        } else if stick_x < -dead {
                            Some(NavButton::Left)
                        } else {
                            None
                        }
                    } else if stick_y > dead {
                        Some(NavButton::Up)
                    } else if stick_y < -dead {
                        Some(NavButton::Down)
                    } else {
                        None
                    };

                    if let Some(dir) = dpad_dir.or(stick_dir) {
                        let now = Instant::now();
                        if held_dir != Some(dir) {
                            held_dir = Some(dir);
                            hold_started = now;
                            next_repeat = now + Duration::from_millis(280);
                            let _ = tx.send(GamepadMsg::Nav(dir));
                        } else if now >= next_repeat {
                            let held_ms = now.saturating_duration_since(hold_started).as_millis();
                            let step_ms = if held_ms > 1200 { 115 } else { 150 };
                            next_repeat = now + Duration::from_millis(step_ms);
                            let _ = tx.send(GamepadMsg::Nav(dir));
                        }
                    } else {
                        held_dir = None;
                    }

                    std::thread::sleep(Duration::from_millis(12));
                }
            });

        stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|msg| (msg, rx))
        })
    })
}
