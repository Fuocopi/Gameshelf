//! Keep launcher graphics quiet between interactions without pausing work.
use crate::{
    model::{ActiveModal, BackdropMode, ClockStyle, SettingsSection, ShelfFocus},
    state::{GameshelfApp, Message},
};
use iced::{mouse, window, Subscription};
use std::time::{Duration, Instant};

const POWER_PREF: &str = "WGPU_POWER_PREF";
const AMBIENT_TIMEOUT: Duration = Duration::from_secs(4);
const AMBIENT_INTERVAL: Duration = Duration::from_millis(33);

// iced_wgpu defaults to the high-performance adapter with antialiasing enabled.
// On dual-GPU AMD systems that can keep a driver thread spinning even when
// the application makes no frame requests. Keep MSAA and let wgpu select an
// efficient compatible adapter. Respect an existing explicit preference.
pub fn prefer_efficient_adapter() -> bool {
    if std::env::var_os(POWER_PREF).is_some() {
        return false;
    }
    std::env::set_var(POWER_PREF, "low");
    true
}

pub fn restore_adapter_preference(temporary: bool) {
    if temporary && std::env::var_os(POWER_PREF).as_deref() == Some("low".as_ref()) {
        std::env::remove_var(POWER_PREF);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Motion {
    Still,
    Ambient,
    Transition,
}

impl GameshelfApp {
    fn motion_at(&self, now: Instant) -> Motion {
        if self.sleeping || !self.window_focused {
            return Motion::Still;
        }
        if self.appearance_peek_until.is_some_and(|until| now < until)
            || self.appearance_peek_alpha < 0.995
        {
            return Motion::Transition;
        }
        if self.config.appearance.reduced_motion {
            return Motion::Still;
        }
        let ach = if self.shelf_focus == ShelfFocus::Achievements {
            1.0
        } else {
            0.0
        };
        let details = if self.shelf_focus == ShelfFocus::Details {
            1.0
        } else {
            0.0
        };
        // One-shot animations may start from an asynchronous image result.
        // Let those finish even after the ambient animation timeout.
        if self.carousel_anim_start.is_some()
            || self.bar_anim_start.is_some()
            || self.backdrop_fade < 0.998
            || self.ach_filter_start.is_some()
            || (self.ach_focus_anim_y - self.ach_focus_idx as f32).abs() > 0.004
            || (self.pill_ach_anim - ach).abs() > 0.01
            || (self.pill_det_anim - details).abs() > 0.01
        {
            return Motion::Transition;
        }
        if self
            .settings_done
            .values()
            .any(|(_, expires)| now < *expires)
        {
            return Motion::Ambient;
        }
        if now.saturating_duration_since(self.last_interaction) >= AMBIENT_TIMEOUT {
            return Motion::Still;
        }
        let studio_preview = matches!(self.active_modal, ActiveModal::Studio(_))
            && matches!(
                self.studio_section,
                SettingsSection::Covers
                    | SettingsSection::Display
                    | SettingsSection::Clock
                    | SettingsSection::Wallpapers
            );
        let waves = self.config.launch.ambient_backdrop_waves
            && (self.config.appearance.backdrop_mode != BackdropMode::Game
                || self.backdrop.is_none())
            && !matches!(self.active_modal, ActiveModal::NowPlaying);
        if studio_preview
            || waves
            || matches!(self.active_modal, ActiveModal::InstallConfirm(_))
            || !self.settings_busy.is_empty()
            || (self.config.appearance.show_clock
                && self.config.appearance.clock_style == ClockStyle::AccentPulse)
        {
            Motion::Ambient
        } else {
            Motion::Still
        }
    }

    pub(crate) fn subscribe_to_motion(&self, subs: &mut Vec<Subscription<Message>>) {
        if !self.window_focused || self.sleeping {
            return;
        }
        let now = Instant::now();
        match self.motion_at(now) {
            Motion::Transition => subs.push(window::frames().map(Message::AnimTick)),
            Motion::Ambient => {
                subs.push(iced::time::every(AMBIENT_INTERVAL).map(Message::AnimTick))
            }
            Motion::Still => {}
        }
        if self.config.appearance.reduced_motion {
            return;
        }
        // Wake on real pointer input only. Frame, clock, and download events
        // must never extend the ambient deadline.
        subs.push(iced::event::listen_with(|event, _, _| match event {
            iced::Event::Mouse(
                mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. },
            )
            | iced::Event::Touch(_) => Some(Message::PointerActivity),
            _ => None,
        }));
        if now.saturating_duration_since(self.last_interaction) >= AMBIENT_TIMEOUT {
            subs.push(iced::event::listen_with(|event, _, _| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    Some(Message::PointerActivity)
                }
                _ => None,
            }));
        }
    }

    #[cfg(test)]
    pub(crate) fn has_active_animations(&self) -> bool {
        self.motion_at(Instant::now()) != Motion::Still
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gamepad::NavButton, test_app};

    #[test]
    fn idle_stops_waves_and_clock_without_interrupting_a_fade() {
        let mut app = test_app();
        let now = Instant::now();
        app.last_interaction = now;
        assert_eq!(app.motion_at(now), Motion::Ambient);
        app.config.appearance.show_clock = true;
        app.config.appearance.clock_style = ClockStyle::AccentPulse;
        let idle = now + AMBIENT_TIMEOUT;
        assert_eq!(app.motion_at(idle), Motion::Still);
        app.backdrop_fade = 0.5;
        assert_eq!(app.motion_at(idle), Motion::Transition);
        app.backdrop_fade = 1.0;
        assert_eq!(app.motion_at(idle), Motion::Still);
    }

    #[test]
    fn background_suspends_motion_and_focus_or_pointer_wakes_it() {
        let mut app = test_app();
        let now = Instant::now();
        app.held_nav_key = Some((NavButton::Right, now, now));
        drop(app.update(Message::WindowEvent(window::Event::Unfocused)));
        assert!(app.held_nav_key.is_none());
        assert_eq!(app.motion_at(now), Motion::Still);
        let mut subs = vec![];
        app.subscribe_to_motion(&mut subs);
        assert!(subs.is_empty());
        drop(app.update(Message::WindowEvent(window::Event::Focused)));
        assert_eq!(app.motion_at(Instant::now()), Motion::Ambient);
        app.last_interaction = Instant::now() - AMBIENT_TIMEOUT;
        drop(app.update(Message::ClockTick));
        assert_eq!(app.motion_at(Instant::now()), Motion::Still);
        drop(app.update(Message::PointerActivity));
        assert_eq!(app.motion_at(Instant::now()), Motion::Ambient);
        app.sleeping = true;
        assert_eq!(app.motion_at(Instant::now()), Motion::Still);
    }
}
