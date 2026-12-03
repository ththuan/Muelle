//! A calm clock and date on the desktop: transparent text near the top of the
//! primary display, centred across it. It sits above the wallpaper but is
//! hidden as soon as an app window reaches it, so it never covers real work.

use chrono::Local;
use muelle_shell::system::primary_monitor;
use windows::{
    UI::Composition::{CompositionBrush, Desktop::DesktopWindowTarget, SpriteVisual},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, RegisterClassW, SW_HIDE,
            SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetWindowPos, ShowWindow, WNDCLASSW,
            WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{Interface, w},
};
use windows_numerics::{Vector2, Vector3};

use crate::gfx::{Gfx, Ink, LabelBrush};

/// Logical size of the transparent area the text lives in.
const AREA_WIDTH: f32 = 360.0;
const AREA_HEIGHT: f32 = 180.0;
const TIME_TOP: f32 = 20.0;
const DATE_TOP: f32 = 118.0;
const TIME_FONT: f32 = 64.0;
const DATE_FONT: f32 = 21.0;
/// Logical gap between the screen top and the text.
const TOP_MARGIN: f32 = 48.0;

pub struct DesktopClock {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    time_shadow: SpriteVisual,
    time: SpriteVisual,
    date_shadow: SpriteVisual,
    date: SpriteVisual,
    scale: f32,
    light: bool,
    time_text: String,
    date_text: String,
    width: f32,
    height: f32,
    bounds: RECT,
    visible: bool,
}

impl DesktopClock {
    pub fn new(gfx: &Gfx, light: bool) -> anyhow::Result<Self> {
        let hwnd = create_window()?;
        // SAFETY: `hwnd` is the live window created above.
        let target = unsafe {
            gfx.compositor
                .cast::<windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop>()?
                .CreateDesktopWindowTarget(hwnd, true)
        };
        let target = match target {
            Ok(target) => target,
            Err(error) => {
                // SAFETY: Our own window, not yet shown.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(error.into());
            }
        };
        let root = gfx.compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;

        let time_shadow = gfx.compositor.CreateSpriteVisual()?;
        let time = gfx.compositor.CreateSpriteVisual()?;
        let date_shadow = gfx.compositor.CreateSpriteVisual()?;
        let date = gfx.compositor.CreateSpriteVisual()?;
        root.Children()?.InsertAtTop(&time_shadow)?;
        root.Children()?.InsertAtTop(&time)?;
        root.Children()?.InsertAtTop(&date_shadow)?;
        root.Children()?.InsertAtTop(&date)?;

        let mut clock = Self {
            hwnd,
            _target: target,
            time_shadow,
            time,
            date_shadow,
            date,
            scale: 0.0,
            light,
            time_text: String::new(),
            date_text: String::new(),
            width: 0.0,
            height: 0.0,
            bounds: RECT::default(),
            visible: false,
        };
        clock.update(gfx, light)?;
        clock.set_visible(true)?;
        Ok(clock)
    }

    /// Repaint when the minute, the date or the palette changes, and keep the
    /// text on the primary display. Cheap when nothing changed.
    pub fn update(&mut self, gfx: &Gfx, light: bool) -> anyhow::Result<()> {
        let Some(monitor) = primary_monitor() else {
            return Ok(());
        };
        let scale = monitor.scale.max(0.5);
        if (scale - self.scale).abs() > 0.001 {
            self.scale = scale;
            self.layout(scale);
        }
        let now = Local::now();
        let time = now.format("%H:%M").to_string();
        let date = now.format("%d/%m/%Y").to_string();
        let theme_changed = light != self.light;
        if theme_changed {
            self.light = light;
        }
        let ink = self.ink();
        let shadow_ink = if self.light { Ink::Light } else { Ink::Dark };
        if self.time_text != time || theme_changed || self.width == 0.0 {
            self.time_text = time;
            let label = gfx.text_brush_sized(&self.time_text, scale, TIME_FONT, true, ink)?;
            self.set_label(&self.time, &label, TIME_TOP * scale, 0.0, 0.0, 1.0)?;
            let shadow =
                gfx.text_brush_sized(&self.time_text, scale, TIME_FONT, true, shadow_ink)?;
            self.set_label(
                &self.time_shadow,
                &shadow,
                TIME_TOP * scale,
                0.0,
                2.0 * scale,
                0.5,
            )?;
        }
        if self.date_text != date || theme_changed || self.width == 0.0 {
            self.date_text = date;
            let label = gfx.text_brush_sized(&self.date_text, scale, DATE_FONT, false, ink)?;
            self.set_label(&self.date, &label, DATE_TOP * scale, 0.0, 0.0, 1.0)?;
            let shadow =
                gfx.text_brush_sized(&self.date_text, scale, DATE_FONT, false, shadow_ink)?;
            self.set_label(
                &self.date_shadow,
                &shadow,
                DATE_TOP * scale,
                0.0,
                1.5 * scale,
                0.5,
            )?;
        }
        self.reposition(monitor.screen)?;
        Ok(())
    }

    pub fn set_visible(&mut self, visible: bool) -> anyhow::Result<()> {
        if self.visible == visible {
            return Ok(());
        }
        // SAFETY: Our own live window.
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        self.visible = visible;
        Ok(())
    }

    #[must_use]
    pub fn bounds(&self) -> RECT {
        self.bounds
    }

    fn layout(&mut self, scale: f32) {
        self.width = (AREA_WIDTH * scale).round().max(1.0);
        self.height = (AREA_HEIGHT * scale).round().max(1.0);
    }

    fn ink(&self) -> Ink {
        if self.light { Ink::Dark } else { Ink::Light }
    }

    fn set_label(
        &self,
        visual: &SpriteVisual,
        label: &LabelBrush,
        top: f32,
        offset_x: f32,
        offset_y: f32,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let brush: CompositionBrush = label.brush.cast()?;
        visual.SetBrush(&brush)?;
        visual.SetSize(Vector2 {
            X: label.width,
            Y: label.height,
        })?;
        visual.SetOffset(Vector3 {
            X: ((self.width - label.width) / 2.0 + offset_x).round(),
            Y: (top + offset_y).round(),
            Z: 0.0,
        })?;
        visual.SetOpacity(opacity)?;
        Ok(())
    }

    fn reposition(&mut self, screen: RECT) -> anyhow::Result<()> {
        let width = self.width as i32;
        let height = self.height as i32;
        let left = screen.left + ((screen.right - screen.left - width) / 2);
        // Close to the top edge, leaving a small gap below the menu bar.
        let top = screen.top + (TOP_MARGIN * self.scale).round() as i32;
        self.bounds = RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        // SAFETY: Our own live window.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                left,
                top,
                width,
                height,
                SWP_NOACTIVATE,
            );
        }
        Ok(())
    }
}

impl Drop for DesktopClock {
    fn drop(&mut self) {
        // SAFETY: Our own window; destroying it also releases its target.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: The defaults handle every message this input-less window receives.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn create_window() -> anyhow::Result<HWND> {
    let class = w!("MuelleDesktopClock");
    // SAFETY: A standard window class for a message-only, click-through card.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let wndclass = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        let _ = RegisterClassW(&wndclass);
        CreateWindowExW(
            WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW
                | WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST,
            class,
            w!("Muelle clock"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(Into::into)
    }
}
