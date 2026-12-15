use crate::launcher;
use crate::model::ControllerBrand;
use gilrs::{Axis, Button, Event, EventType, Gilrs};
use iced::futures::stream;
use iced::Subscription;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub static COVER_CROP_MODE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub enum GamepadMsg {
    BrandDetected(ControllerBrand),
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
}

fn detect_brand(name: &str) -> ControllerBrand {
    let l = name.to_ascii_lowercase();
    if l.contains("playstation") || l.contains("dualsense") || l.contains("dualshock") || l.contains("sony") {
        ControllerBrand::PlayStation
    } else if l.contains("nintendo") || l.contains("switch") || l.contains("pro controller") || l.contains("joy-con") {
        ControllerBrand::Nintendo
    } else if l.contains("xbox") || l.contains("xinput") || l.contains("045e") {
        ControllerBrand::Xbox
    } else {
        ControllerBrand::Generic
    }
}

pub fn subscription() -> Subscription<GamepadMsg> {
    Subscription::run(|| {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<GamepadMsg>();
        std::thread::Builder::new()
            .name("gameshelf-gamepad".to_string())
            .spawn(move || {
                let Ok(mut gilrs) = Gilrs::new() else {
                    return;
                };

                let mut active_connected = false;
                for (_id, gp) in gilrs.gamepads() {
                    if gp.is_connected() {
                        active_connected = true;
                        let _ = tx.send(GamepadMsg::BrandDetected(detect_brand(gp.name())));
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
                    while let Some(Event { id, event, .. }) = gilrs.next_event() {
                        let gp = gilrs.gamepad(id);
                        match event {
                            EventType::Connected => {
                                active_connected = true;
                                let _ = tx.send(GamepadMsg::BrandDetected(detect_brand(gp.name())));
                                let _ = tx.send(GamepadMsg::ConnectionChanged(true));
                            }
                            EventType::Disconnected => {
                                let still_any = gilrs.gamepads().any(|(_, g)| g.is_connected());
                                if still_any != active_connected {
                                    active_connected = still_any;
                                    let _ = tx.send(GamepadMsg::ConnectionChanged(still_any));
                                }
                            }
                            EventType::ButtonPressed(btn, _) if !sleeping => {
                                match btn {
                                    Button::DPadUp => dpad_dir = Some(NavButton::Up),
                                    Button::DPadDown => dpad_dir = Some(NavButton::Down),
                                    Button::DPadLeft => dpad_dir = Some(NavButton::Left),
                                    Button::DPadRight => dpad_dir = Some(NavButton::Right),
                                    Button::South => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::Confirm));
                                    }
                                    Button::East => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::Back));
                                    }
                                    Button::West => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::ActionX));
                                    }
                                    Button::North => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::ActionY));
                                    }
                                    Button::LeftTrigger => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::PrevTab));
                                    }
                                    Button::RightTrigger => {
                                        let _ = tx.send(GamepadMsg::Nav(NavButton::NextTab));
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
                            EventType::AxisChanged(Axis::LeftStickX, v, _) => stick_x = v,
                            EventType::AxisChanged(Axis::LeftStickY, v, _) => stick_y = v,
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
                        std::thread::sleep(Duration::from_millis(60));
                        continue;
                    } else if sleeping {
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

                    // Unified fast accelerating directional repeat (D-pad + Left Stick; D-pad only in crop mode so stick zooms cleanly)
                    let dead = 0.56;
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
