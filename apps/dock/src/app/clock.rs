//! Desktop clock lifecycle and coverage checks.

use anyhow::Result;
use muelle_shell::tracker;
use std::time::Instant;
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

use crate::desktop_clock::{ClockSettings, DesktopClock};

use super::{App, CLOCK_INTERVAL_MS, CLOCK_TIMER};

impl App {
    /// Creates, updates or removes the desktop clock as Settings chose.
    pub(super) fn sync_desktop_clock(&mut self) -> Result<()> {
        if !self.config.desktop_clock {
            if self.desktop_clock.take().is_some() {
                // SAFETY: Our own input window and timer.
                unsafe {
                    let _ = KillTimer(Some(self.input), CLOCK_TIMER);
                }
            }
            return Ok(());
        }
        if self.desktop_clock.is_none() {
            let settings = ClockSettings::from_config(&self.config, None);
            match DesktopClock::new(&self.gfx, settings) {
                Ok(clock) => {
                    self.desktop_clock = Some(clock);
                    // SAFETY: Our own input window; the timer is replaced by
                    // another start and ends with the process.
                    unsafe {
                        SetTimer(Some(self.input), CLOCK_TIMER, CLOCK_INTERVAL_MS, None);
                    }
                }
                Err(error) => {
                    muelle_shell::log::line(&format!("reloj de escritorio: {error:#}"));
                    return Ok(());
                }
            }
        }
        self.desktop_clock_tick()
    }

    pub(super) fn desktop_clock_tick(&mut self) -> Result<()> {
        let weather = self.clock_weather_text();
        let settings = ClockSettings::from_config(&self.config, weather);
        let (bounds, position) = {
            let Some(clock) = self.desktop_clock.as_mut() else {
                return Ok(());
            };
            clock.update(&self.gfx, &settings)?;
            (clock.bounds(), clock.take_position())
        };
        if let Some((x, y)) = position {
            self.save_clock_position(x, y);
        }
        let foreground = tracker::foreground_window();
        let shell_ui = foreground != 0 && {
            let window = HWND(foreground as *mut _);
            tracker::is_task_switcher(window) || {
                let class = tracker::foreground_class().to_ascii_lowercase();
                [
                    "startmenuexperiencehost.exe",
                    "shellexperiencehost.exe",
                    "searchhost.exe",
                    "textinputhost.exe",
                    "lockapp.exe",
                ]
                .iter()
                .any(|host| class.ends_with(host))
            }
        };
        let covered = self.fullscreen
            || shell_ui
            || self
                .windows
                .iter()
                .filter(|window| !window.minimized && !is_cloaked(window.hwnd))
                .any(|window| {
                    tracker::visible_rect(window.hwnd).is_some_and(|rect| overlaps(rect, bounds))
                });
        if let Some(clock) = self.desktop_clock.as_mut() {
            clock.set_visible(!covered)?;
        }
        Ok(())
    }

    /// The wallpaper changed: the clock's contrast hint may have changed too.
    pub(super) fn refresh_clock_wallpaper(&mut self) {
        if let Some(clock) = self.desktop_clock.as_mut() {
            clock.refresh_wallpaper();
        }
    }

    /// Temperature and condition for the clock's third line, when the weather
    /// card already has data. Never starts a request of its own.
    fn clock_weather_text(&self) -> Option<String> {
        if !self.config.desktop_clock_weather || !self.config.weather {
            return None;
        }
        let cache = self.weather.cached(Instant::now())?;
        let degrees = crate::weather::degrees(
            cache.forecast.current.temperature_c,
            self.config.weather_temperature_unit,
        );
        let unit = self.config.weather_temperature_unit.symbol();
        let condition = crate::weather::text::text(crate::strings::language())
            .condition(cache.forecast.current.condition);
        Some(format!(
            "{}{} · {}",
            degrees.trim_end_matches('°'),
            unit,
            condition
        ))
    }

    /// A drag finished: remember its logical offset without overwriting any
    /// preference Settings changed meanwhile.
    fn save_clock_position(&mut self, x: i32, y: i32) {
        if self.config.desktop_clock_offset_x == x && self.config.desktop_clock_offset_y == y {
            return;
        }
        self.config.desktop_clock_offset_x = x;
        self.config.desktop_clock_offset_y = y;
        let patch = serde_json::Map::from_iter([
            ("desktopClockOffsetX".to_owned(), serde_json::json!(x)),
            ("desktopClockOffsetY".to_owned(), serde_json::json!(y)),
        ]);
        if let Err(error) = muelle_config::update_preferences(&muelle_config::default_path(), patch)
        {
            muelle_shell::log::line(&format!("posición del reloj: {error}"));
        }
    }
}

fn overlaps(a: RECT, b: RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Windows on another virtual desktop (or a suspended Store app) keep a
/// visible flag and a full-screen rectangle, but the user cannot see them.
fn is_cloaked(hwnd: isize) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is a valid output of the requested size.
    unsafe {
        let _ = DwmGetWindowAttribute(
            HWND(hwnd as *mut _),
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
    }
    cloaked != 0
}
