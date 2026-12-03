//! Desktop clock lifecycle and coverage checks.

use anyhow::Result;
use muelle_shell::tracker;
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

use crate::{appearance, desktop_clock::DesktopClock};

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
            match DesktopClock::new(&self.gfx, appearance::light()) {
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
        let light = appearance::light();
        let Some(clock) = self.desktop_clock.as_mut() else {
            return Ok(());
        };
        clock.update(&self.gfx, light)?;
        let bounds = clock.bounds();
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
        clock.set_visible(!covered)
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
