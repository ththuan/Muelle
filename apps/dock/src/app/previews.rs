//! Window preview dwell, presentation and stable ordering tests.

use anyhow::Result;
use muelle_core::magnify::magnify;
use windows::Win32::{
    Foundation::POINT,
    UI::WindowsAndMessaging::{GetCursorPos, KillTimer, SetTimer},
};

use crate::{
    multi_window_view::{self, MultiWindowView},
    scene::Theme,
};

use super::{App, HIDE_DELAY_MS, HIDE_TIMER, PREVIEW_DWELL_MS, PREVIEW_TIMER, Role, window_of};

impl App {
    pub(super) fn preview_target(&self) -> Option<(&str, usize)> {
        if !self.hovering
            || self.menu_open
            || self.weather.popup.is_some()
            || self.press.is_some()
            || self.drag.is_some()
            || self.drag_over
            || self.fullscreen
            || self.switching
            || self.group_view.is_some()
        {
            return None;
        }
        let index = self.hovered?;
        let entry = self.entries.get(index)?;
        let id = entry.id.as_deref()?;
        let has_windows = match entry.role {
            Role::App if entry.running => self
                .windows
                .iter()
                .filter(|window| window.app_id == id)
                .nth(0)
                .is_some(),
            Role::Window => {
                window_of(id).is_some_and(|hwnd| self.windows.iter().any(|w| w.hwnd == hwnd))
            }
            _ => false,
        };
        has_windows.then_some((id, index))
    }

    pub(super) fn aim_preview(&mut self) {
        let target = self.preview_target().map(|(id, _)| id);
        if self
            .preview
            .as_ref()
            .is_some_and(|picker| target.is_none_or(|id| id == picker.app_id))
        {
            self.cancel_preview_dwell();
            return;
        }
        if target == self.preview_candidate.as_deref() {
            return;
        }
        let candidate = target.map(str::to_owned);
        // Crossing a neighbor on the way to a card must not destroy the
        // current picker. A replacement has the same dwell as first opening.
        self.cancel_preview_dwell();
        if candidate.is_some() {
            // SAFETY: The timer belongs to our UI window.
            unsafe { SetTimer(Some(self.input), PREVIEW_TIMER, PREVIEW_DWELL_MS, None) };
            self.preview_candidate = candidate;
        }
    }

    pub(super) fn cancel_preview_dwell(&mut self) {
        if self.preview_candidate.take().is_some() {
            // SAFETY: The one-shot dwell belongs to our UI window.
            unsafe {
                let _ = KillTimer(Some(self.input), PREVIEW_TIMER);
            }
        }
    }

    pub(super) fn close_preview(&mut self) {
        if self.preview_candidate.take().is_none() && self.preview.is_none() {
            return;
        }
        // SAFETY: The timer belongs to our UI window.
        unsafe {
            let _ = KillTimer(Some(self.input), PREVIEW_TIMER);
        }
        if self.preview.take().is_some() && self.config.hides_automatically() && !self.hovering {
            unsafe { SetTimer(Some(self.input), HIDE_TIMER, HIDE_DELAY_MS, None) };
        }
    }

    pub(super) fn preview_tick(&mut self) -> Result<()> {
        let mut point = POINT::default();
        // SAFETY: Read-only pointer and window queries on the UI thread.
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            self.close_preview();
            return Ok(());
        }
        // SAFETY: End the one-shot dwell before creating the preview.
        unsafe {
            let _ = KillTimer(Some(self.input), PREVIEW_TIMER);
        }
        let Some(candidate) = self.preview_candidate.take() else {
            return Ok(());
        };
        let Some((id, index)) = self.preview_target() else {
            return Ok(());
        };
        if id != candidate
            || unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(point) }
                != self.input
        {
            return Ok(());
        }
        let Some(stage) = &self.stage else {
            return Ok(());
        };
        let state = magnify(
            &stage.layout,
            self.cursor,
            self.amount.value,
            &stage.magnifier,
        );
        let rect = &state.rects[index];
        let anchor = stage.screen_rect(*rect);
        let windows = self.preview_windows(&candidate);
        if windows.is_empty() {
            return Ok(());
        }
        self.preview = Some(MultiWindowView::show(
            &self.gfx,
            candidate,
            windows,
            &multi_window_view::Anchor {
                icon: anchor,
                screen: stage.key.screen,
                edge: stage.frame.edge,
            },
            stage.scale,
            Theme::new(stage.key.look),
        )?);
        // The view owns its animation and dismissal timer while it is open.
        self.render()?;
        Ok(())
    }

    fn preview_windows(&self, id: &str) -> Vec<isize> {
        if let Some(hwnd) = window_of(id) {
            self.windows
                .iter()
                .find(|w| w.hwnd == hwnd)
                .map(|w| w.hwnd)
                .into_iter()
                .collect()
        } else {
            self.preview_order.windows_of(&self.windows, id)
        }
    }

    pub(super) fn sync_preview(&mut self) -> Result<()> {
        let Some(view) = &self.preview else {
            return Ok(());
        };
        let windows = self.preview_windows(&view.app_id);
        if windows.is_empty() {
            self.close_preview();
        } else if !view.matches(&windows)
            && let Some(view) = &mut self.preview
        {
            view.sync_windows(&self.gfx, windows)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod preview_order_tests {
    use super::super::PreviewOrder;
    use muelle_shell::tracker::TrackedWindow;

    fn window(hwnd: isize, app: &str, minimized: bool) -> TrackedWindow {
        TrackedWindow {
            hwnd,
            app_id: app.into(),
            program: app.into(),
            minimized,
        }
    }

    #[test]
    fn activation_and_minimizing_do_not_move_preview_cards() {
        let mut order = PreviewOrder::default();
        order.update(&[
            window(3, "browser", false),
            window(2, "browser", false),
            window(1, "browser", false),
        ]);
        let current = [
            window(1, "browser", false),
            window(3, "browser", true),
            window(2, "browser", false),
        ];
        order.update(&current);
        assert_eq!(order.windows_of(&current, "browser"), vec![1, 2, 3]);
        assert_eq!(
            current[0].hwnd, 1,
            "activation order must remain independent"
        );
    }

    #[test]
    fn newly_opened_windows_append_and_closed_windows_leave_no_stale_positions() {
        let mut order = PreviewOrder::default();
        order.update(&[window(2, "browser", false), window(1, "browser", false)]);
        let current = [window(3, "browser", false), window(1, "browser", false)];
        order.update(&current);
        assert_eq!(order.windows_of(&current, "browser"), vec![1, 3]);
        let current = [
            window(2, "browser", false),
            window(3, "browser", false),
            window(1, "browser", false),
        ];
        order.update(&current);
        assert_eq!(order.windows_of(&current, "browser"), vec![1, 3, 2]);
    }

    #[test]
    fn app_groups_keep_their_order_when_other_apps_change() {
        let mut order = PreviewOrder::default();
        order.update(&[
            window(3, "editor", false),
            window(2, "browser", false),
            window(1, "browser", false),
        ]);
        let current = [
            window(4, "editor", false),
            window(2, "browser", false),
            window(1, "browser", false),
        ];
        order.update(&current);
        assert_eq!(order.windows_of(&current, "browser"), vec![1, 2]);
        assert_eq!(order.windows_of(&current, "editor"), vec![4]);
        order.update(&[]);
        assert!(order.0.is_empty());
    }

    #[test]
    #[ignore = "Offscreen owned HWNDs and DWM only; no user input, focus or settings changes"]
    fn crossing_a_neighbor_icon_does_not_destroy_the_open_window_picker() -> anyhow::Result<()> {
        use crate::{
            app::{
                Entry, Role,
                visibility::tests::{Fixture, queue},
            },
            multi_window_view::{Anchor, MultiWindowView},
            scene::Theme,
        };
        use muelle_core::{frame::DockEdge, layout::ItemKind};
        use windows::Win32::Foundation::RECT;
        let _queue = queue()?;
        let mut fixture = Fixture::new()?;
        let app = &mut fixture.app;
        app.windows = vec![
            window(app.visual.0 as isize, "putty", false),
            window(app.input.0 as isize, "editor", false),
        ];
        app.entries = ["putty", "editor"]
            .map(|id| Entry {
                kind: ItemKind::Icon,
                id: Some(id.into()),
                role: Role::App,
                running: true,
                members: Vec::new(),
            })
            .to_vec();
        app.preview = Some(MultiWindowView::show(
            &app.gfx,
            "putty".into(),
            vec![app.visual.0 as isize],
            &Anchor {
                icon: RECT {
                    left: -32000,
                    top: -31000,
                    right: -31940,
                    bottom: -30940,
                },
                screen: RECT {
                    left: -33000,
                    top: -33000,
                    right: -30000,
                    bottom: -30000,
                },
                edge: DockEdge::Bottom,
            },
            1.0,
            Theme::new(crate::appearance::current()),
        )?);
        app.hovering = true;
        app.hovered = Some(1);
        app.aim_preview();
        assert_eq!(
            app.preview.as_ref().map(|view| view.app_id.as_str()),
            Some("putty"),
            "a neighboring icon must dwell before replacing the picker"
        );
        assert_eq!(app.preview_candidate.as_deref(), Some("editor"));
        app.hovered = Some(0);
        app.aim_preview();
        assert!(
            app.preview_candidate.is_none(),
            "returning to the source cancels replacement"
        );
        app.hovered = Some(1);
        app.aim_preview();
        app.on_mouse_leave()?;
        assert!(
            app.preview.is_some(),
            "leaving the dock hands the picker to its own dismissal logic"
        );
        assert!(
            app.preview_candidate.is_none(),
            "leaving cancels the neighboring icon's dwell"
        );
        // Reuse the same open picker as sessions appear/disappear. The old
        // implementation closed it even though the app's icon did not move.
        app.preview_order.update(&app.windows);
        app.sync_preview()?;
        assert!(app.preview.is_some());
        app.windows[1].app_id = "putty".into();
        app.sync_preview()?;
        assert!(
            app.preview
                .as_ref()
                .is_some_and(|view| view.matches(&[app.visual.0 as isize, app.input.0 as isize]))
        );
        app.windows.remove(0);
        app.preview_order.update(&app.windows);
        app.sync_preview()?;
        assert!(
            app.preview
                .as_ref()
                .is_some_and(|view| view.matches(&[app.input.0 as isize]))
        );
        // A minimized-window tile addresses an HWND, not an app identifier.
        app.preview
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("picker unexpectedly closed"))?
            .app_id = crate::app::window_id(app.input.0 as isize);
        app.sync_preview()?;
        assert!(app.preview.is_some());
        app.windows.clear();
        app.sync_preview()?;
        assert!(
            app.preview.is_none(),
            "the last closed session dismisses the picker"
        );
        app.close_preview();
        Ok(())
    }
}
