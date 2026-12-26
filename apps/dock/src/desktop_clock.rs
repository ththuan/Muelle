//! A calm clock and date on the desktop: transparent text near the top of the
//! primary display, centred across it. It sits above the wallpaper but is
//! hidden as soon as an app window reaches it, so it never covers real work.
//!
//! The text itself is interactive (the rest of its window passes clicks
//! through): a click opens the Windows Clock, a drag moves it. The position is
//! saved as logical offsets from the default top-centre spot.

use chrono::{Datelike, Local, Timelike};
use muelle_config::Language;
use muelle_shell::{imagery, launcher, system::primary_monitor};
use windows::{
    UI::Composition::{CompositionBrush, Desktop::DesktopWindowTarget, SpriteVisual},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SYSTEMTIME, WPARAM},
        Globalization::{
            ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_FORCE24HOURFORMAT,
            TIME_FORMAT_FLAGS,
        },
        Graphics::Gdi::ScreenToClient,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetCursorPos,
                GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, RegisterClassW, SW_HIDE,
                SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
                ShowWindow, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_NCHITTEST, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{HSTRING, Interface, PCWSTR, w},
};
use windows_numerics::{Vector2, Vector3};

use crate::gfx::{Gfx, Ink, LabelBrush};

/// Logical gap between the screen top and the time.
const TOP_MARGIN: f32 = 48.0;
/// Logical padding around the text, part of the (otherwise transparent) window.
const PAD_X: f32 = 24.0;
const PAD_BOTTOM: f32 = 12.0;
/// Logical gap between the time and the date.
const TIME_DATE_GAP: f32 = 8.0;
/// Logical gap between the date and the weather line.
const DATE_WEATHER_GAP: f32 = 2.0;
/// Below this theme value the wallpaper is too bright for light text.
const WALLPAPER_LIGHT: f32 = 0.55;

/// The settings the clock needs for one repaint.
#[derive(Clone, PartialEq)]
pub struct ClockSettings {
    pub light: bool,
    pub format_24_hour: bool,
    pub seconds: bool,
    pub weekday: bool,
    pub weather: Option<String>,
    pub font_size: u32,
    pub opacity: u32,
    pub auto_contrast: bool,
    pub click: bool,
    pub offset_x: i32,
    pub offset_y: i32,
}

impl ClockSettings {
    pub fn from_config(config: &muelle_config::Config, weather: Option<String>) -> Self {
        Self {
            light: crate::appearance::light(),
            format_24_hour: config.desktop_clock_24_hour,
            seconds: config.desktop_clock_seconds,
            weekday: config.desktop_clock_weekday,
            weather,
            font_size: config.desktop_clock_font_size,
            opacity: config.desktop_clock_opacity,
            auto_contrast: config.desktop_clock_auto_contrast,
            click: config.desktop_clock_click,
            offset_x: config.desktop_clock_offset_x,
            offset_y: config.desktop_clock_offset_y,
        }
    }
}

/// Pixels of the text that accept the pointer, in window coordinates.
#[derive(Default)]
struct Interaction {
    time: RECT,
    date: RECT,
    weather: RECT,
    scale: f32,
    /// Where the default top-centre position would put the window.
    default_left: i32,
    default_top: i32,
    drag: Option<Drag>,
    /// A finished drag, ready for the app to persist.
    pending: Option<(i32, i32)>,
    /// Whether a click without movement opens the Clock app.
    click: bool,
}

struct Drag {
    start_x: i32,
    start_y: i32,
    window_x: i32,
    window_y: i32,
    moved: bool,
}

impl Interaction {
    fn hit(&self, point: POINT) -> bool {
        [self.time, self.date, self.weather].iter().any(|rect| {
            rect.right > rect.left
                && rect.bottom > rect.top
                && point.x >= rect.left
                && point.x < rect.right
                && point.y >= rect.top
                && point.y < rect.bottom
        })
    }
}

pub struct DesktopClock {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    time_shadow: SpriteVisual,
    time: SpriteVisual,
    date_shadow: SpriteVisual,
    date: SpriteVisual,
    weather_shadow: SpriteVisual,
    weather: SpriteVisual,
    interaction: Box<Interaction>,
    settings: ClockSettings,
    scale: f32,
    wallpaper_luminance: Option<f32>,
    time_text: String,
    date_text: String,
    weather_text: String,
    width: f32,
    height: f32,
    bounds: RECT,
    visible: bool,
}

impl DesktopClock {
    pub fn new(gfx: &Gfx, settings: ClockSettings) -> anyhow::Result<Self> {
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
        let weather_shadow = gfx.compositor.CreateSpriteVisual()?;
        let weather = gfx.compositor.CreateSpriteVisual()?;
        root.Children()?.InsertAtTop(&time_shadow)?;
        root.Children()?.InsertAtTop(&time)?;
        root.Children()?.InsertAtTop(&date_shadow)?;
        root.Children()?.InsertAtTop(&date)?;
        root.Children()?.InsertAtTop(&weather_shadow)?;
        root.Children()?.InsertAtTop(&weather)?;

        let mut clock = Self {
            hwnd,
            _target: target,
            time_shadow,
            time,
            date_shadow,
            date,
            weather_shadow,
            weather,
            interaction: Box::new(Interaction::default()),
            settings,
            scale: 0.0,
            wallpaper_luminance: None,
            time_text: String::new(),
            date_text: String::new(),
            weather_text: String::new(),
            width: 0.0,
            height: 0.0,
            bounds: RECT::default(),
            visible: false,
        };
        // SAFETY: The box lives in `clock` for as long as the window does.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&raw mut *clock.interaction) as isize);
        }
        clock.wallpaper_luminance = wallpaper_luminance(hwnd);
        let settings = clock.settings.clone();
        clock.update(gfx, &settings)?;
        clock.set_visible(true)?;
        Ok(clock)
    }

    /// Repaint when the minute, the date, a setting or the palette changes,
    /// and keep the text on the primary display. Cheap when nothing changed.
    pub fn update(&mut self, gfx: &Gfx, incoming: &ClockSettings) -> anyhow::Result<()> {
        let Some(monitor) = primary_monitor() else {
            return Ok(());
        };
        let scale = monitor.scale.max(0.5);
        let scale_changed = (scale - self.scale).abs() > 0.001;
        if scale_changed {
            self.scale = scale;
        }
        let mut settings = incoming.clone();
        if let Some((x, y)) = self.interaction.pending {
            // A drag just finished: show it at once, even before the app has
            // persisted the offset.
            settings.offset_x = x;
            settings.offset_y = y;
        }
        let theme_changed = settings.light != self.settings.light
            || settings.auto_contrast != self.settings.auto_contrast;
        let now = Local::now();
        let time = clock_time(&now, &settings);
        let date = clock_date(&now, &settings);
        let weather = settings.weather.clone().unwrap_or_default();
        let repaint = self.time_text.is_empty()
            || self.time_text != time
            || self.date_text != date
            || self.weather_text != weather
            || theme_changed
            || settings.font_size != self.settings.font_size
            || settings.opacity != self.settings.opacity
            || settings.weekday != self.settings.weekday
            || settings.seconds != self.settings.seconds
            || settings.format_24_hour != self.settings.format_24_hour
            || settings.weather.is_some() != self.settings.weather.is_some()
            || scale_changed
            || self.width == 0.0;
        self.settings = settings;
        self.time_text = time;
        self.date_text = date;
        self.weather_text = weather;
        if repaint {
            self.repaint(gfx)?;
        }
        self.reposition(monitor.screen)?;
        Ok(())
    }

    /// The wallpaper can change while the clock is running; only its ink may
    /// follow, so rebuild on the next tick.
    pub fn refresh_wallpaper(&mut self) {
        self.wallpaper_luminance = wallpaper_luminance(self.hwnd);
        self.time_text.clear();
    }

    /// Offsets chosen by dragging, in logical pixels, if the user just moved it.
    pub fn take_position(&mut self) -> Option<(i32, i32)> {
        self.interaction.pending.take()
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

    fn repaint(&mut self, gfx: &Gfx) -> anyhow::Result<()> {
        let scale = self.scale;
        let time_font = self.settings.font_size as f32;
        let date_font = (time_font * 0.34).round().clamp(14.0, 42.0);
        let weather_font = (time_font * 0.28).round().clamp(13.0, 34.0);
        let ink = self.ink();
        let shadow_ink = if ink == Ink::Dark {
            Ink::Light
        } else {
            Ink::Dark
        };
        let opacity = self.settings.opacity as f32 / 100.0;

        let time_main = gfx.text_brush_sized(&self.time_text, scale, time_font, true, ink)?;
        let time_shadow =
            gfx.text_brush_sized(&self.time_text, scale, time_font, true, shadow_ink)?;
        let date_main = gfx.text_brush_sized(&self.date_text, scale, date_font, false, ink)?;
        let date_shadow =
            gfx.text_brush_sized(&self.date_text, scale, date_font, false, shadow_ink)?;
        let weather_main = if self.weather_text.is_empty() {
            None
        } else {
            Some(gfx.text_brush_sized(&self.weather_text, scale, weather_font, false, ink)?)
        };
        let weather_shadow = if self.weather_text.is_empty() {
            None
        } else {
            Some(gfx.text_brush_sized(
                &self.weather_text,
                scale,
                weather_font,
                false,
                shadow_ink,
            )?)
        };

        let content_width = time_main
            .width
            .max(date_main.width)
            .max(weather_main.as_ref().map_or(0.0, |label| label.width));
        self.width = (content_width + PAD_X * 2.0 * scale).round().max(1.0);
        let time_top = 0.0;
        let date_top = time_main.height + TIME_DATE_GAP * scale;
        let weather_top = date_top + date_main.height + DATE_WEATHER_GAP * scale;
        self.height = (if let Some(weather) = &weather_main {
            weather_top + weather.height
        } else {
            date_top + date_main.height
        } + PAD_BOTTOM * scale)
            .round()
            .max(1.0);

        self.interaction.time =
            self.set_label(&self.time, &time_main, time_top, 0.0, 0.0, opacity)?;
        self.set_label(
            &self.time_shadow,
            &time_shadow,
            time_top,
            0.0,
            2.0 * scale,
            0.45 * opacity,
        )?;
        self.interaction.date =
            self.set_label(&self.date, &date_main, date_top, 0.0, 0.0, opacity)?;
        self.set_label(
            &self.date_shadow,
            &date_shadow,
            date_top,
            0.0,
            1.5 * scale,
            0.45 * opacity,
        )?;
        if let (Some(main), Some(shadow)) = (&weather_main, &weather_shadow) {
            self.interaction.weather =
                self.set_label(&self.weather, main, weather_top, 0.0, 0.0, opacity)?;
            self.set_label(
                &self.weather_shadow,
                shadow,
                weather_top,
                0.0,
                scale,
                0.45 * opacity,
            )?;
        } else {
            self.interaction.weather = RECT::default();
            self.weather.SetOpacity(0.0)?;
            self.weather_shadow.SetOpacity(0.0)?;
        }
        Ok(())
    }

    fn ink(&self) -> Ink {
        let dark = if self.settings.auto_contrast {
            self.wallpaper_luminance
                .map_or(self.settings.light, |luminance| luminance > WALLPAPER_LIGHT)
        } else {
            self.settings.light
        };
        if dark { Ink::Dark } else { Ink::Light }
    }

    fn set_label(
        &self,
        visual: &SpriteVisual,
        label: &LabelBrush,
        top: f32,
        offset_x: f32,
        offset_y: f32,
        opacity: f32,
    ) -> anyhow::Result<RECT> {
        let brush: CompositionBrush = label.brush.cast()?;
        visual.SetBrush(&brush)?;
        visual.SetSize(Vector2 {
            X: label.width,
            Y: label.height,
        })?;
        let x = ((self.width - label.width) / 2.0 + offset_x).round();
        let y = (top + offset_y).round();
        visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
        visual.SetOpacity(opacity)?;
        Ok(RECT {
            left: x as i32,
            top: y as i32,
            right: (x + label.width) as i32,
            bottom: (y + label.height) as i32,
        })
    }

    fn reposition(&mut self, screen: RECT) -> anyhow::Result<()> {
        let width = self.width as i32;
        let height = self.height as i32;
        let screen_width = screen.right - screen.left;
        let default_left = screen.left + ((screen_width - width) / 2);
        let default_top = screen.top + (TOP_MARGIN * self.scale).round() as i32;
        let mut left = default_left + (self.settings.offset_x as f32 * self.scale).round() as i32;
        let mut top = default_top + (self.settings.offset_y as f32 * self.scale).round() as i32;
        left = left.clamp(screen.left, (screen.right - width).max(screen.left));
        top = top.clamp(screen.top, (screen.bottom - height).max(screen.top));
        self.bounds = RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        {
            let interaction = &mut *self.interaction;
            interaction.scale = self.scale;
            interaction.default_left = default_left;
            interaction.default_top = default_top;
            interaction.click = self.settings.click;
        }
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
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// The text visible at `point` takes the click; every other pixel of the
/// transparent window passes it through to the desktop and apps below.
unsafe fn hit_test(hwnd: HWND, lparam: LPARAM) -> bool {
    let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
    let mut point = POINT { x, y };
    // SAFETY: The caller passes a live window message.
    unsafe {
        let _ = ScreenToClient(hwnd, &mut point);
    }
    // SAFETY: The pointer belongs to the live clock window.
    unsafe { state_of(hwnd) }.is_some_and(|interaction| interaction.hit(point))
}

/// # Safety
/// `hwnd` must be a live `DesktopClock` window.
unsafe fn state_of<'a>(hwnd: HWND) -> Option<&'a mut Interaction> {
    // SAFETY: Set by `DesktopClock::new` and cleared before it is destroyed.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Interaction;
    (!pointer.is_null()).then(|| unsafe { &mut *pointer })
}

fn open_clock() {
    if let Err(error) = launcher::open("ms-clock:") {
        muelle_shell::log::line(&format!("reloj: {error}"));
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            // SAFETY: A hit test message for this live window.
            if unsafe { hit_test(hwnd, lparam) } {
                return LRESULT(1); // HTCLIENT
            }
            return LRESULT(-1); // HTTRANSPARENT
        }
        WM_LBUTTONDOWN => {
            // SAFETY: The pointer belongs to the live clock window.
            if let Some(interaction) = unsafe { state_of(hwnd) } {
                let mut cursor = POINT::default();
                let mut rect = RECT::default();
                // SAFETY: Both receive valid outputs.
                unsafe {
                    let _ = GetCursorPos(&mut cursor);
                    let _ = GetWindowRect(hwnd, &mut rect);
                    let _ = SetCapture(hwnd);
                }
                interaction.drag = Some(Drag {
                    start_x: cursor.x,
                    start_y: cursor.y,
                    window_x: rect.left,
                    window_y: rect.top,
                    moved: false,
                });
                return LRESULT(0);
            }
        }
        WM_MOUSEMOVE => {
            // SAFETY: The pointer belongs to the live clock window.
            if let Some(interaction) = unsafe { state_of(hwnd) }
                && let Some(drag) = &mut interaction.drag
            {
                let mut cursor = POINT::default();
                // SAFETY: Valid output for this call.
                unsafe {
                    let _ = GetCursorPos(&mut cursor);
                }
                let dx = cursor.x - drag.start_x;
                let dy = cursor.y - drag.start_y;
                if dx.abs() > 3 || dy.abs() > 3 {
                    drag.moved = true;
                }
                // SAFETY: Our own window, kept at its size and z-order.
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        drag.window_x + dx,
                        drag.window_y + dy,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                return LRESULT(0);
            }
        }
        WM_LBUTTONUP => {
            // SAFETY: The pointer belongs to the live clock window.
            if let Some(interaction) = unsafe { state_of(hwnd) }
                && let Some(drag) = interaction.drag.take()
            {
                // SAFETY: Releases the capture set on press.
                unsafe {
                    let _ = ReleaseCapture();
                }
                if drag.moved {
                    let mut rect = RECT::default();
                    // SAFETY: Valid output for this call.
                    unsafe {
                        let _ = GetWindowRect(hwnd, &mut rect);
                    }
                    let scale = interaction.scale.max(0.5);
                    interaction.pending = Some((
                        ((rect.left - interaction.default_left) as f32 / scale).round() as i32,
                        ((rect.top - interaction.default_top) as f32 / scale).round() as i32,
                    ));
                } else if interaction.click {
                    open_clock();
                }
                return LRESULT(0);
            }
        }
        WM_CAPTURECHANGED => {
            // SAFETY: The pointer belongs to the live clock window.
            if let Some(interaction) = unsafe { state_of(hwnd) } {
                interaction.drag = None;
            }
        }
        _ => {}
    }
    // SAFETY: The defaults handle every other message this window receives.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn create_window() -> anyhow::Result<HWND> {
    let class = w!("MuelleDesktopClock");
    // SAFETY: A standard window class for the transparent clock.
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
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST,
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

/// Localized time through Windows' own format data, so the AM/PM marker and
/// digits follow the language chosen in Settings. Chrono is the fallback.
fn clock_time(now: &chrono::DateTime<Local>, settings: &ClockSettings) -> String {
    let system = system_time(now);
    let locale = locale_name(crate::strings::language());
    let format = match (settings.format_24_hour, settings.seconds) {
        (true, true) => w!("HH:mm:ss"),
        (true, false) => w!("HH:mm"),
        (false, true) => w!("hh:mm:ss tt"),
        (false, false) => w!("hh:mm tt"),
    };
    let mut buffer = [0u16; 64];
    let count = unsafe {
        GetTimeFormatEx(
            locale
                .as_ref()
                .map_or(PCWSTR::null(), |locale| PCWSTR(locale.as_ptr())),
            if settings.format_24_hour {
                TIME_FORCE24HOURFORMAT
            } else {
                TIME_FORMAT_FLAGS(0)
            },
            Some(&system),
            format,
            Some(&mut buffer),
        )
    };
    if count > 0 {
        return String::from_utf16_lossy(&buffer[..(count as usize).min(buffer.len())]);
    }
    let format = match (settings.format_24_hour, settings.seconds) {
        (true, true) => "%H:%M:%S",
        (true, false) => "%H:%M",
        (false, true) => "%I:%M:%S %p",
        (false, false) => "%I:%M %p",
    };
    now.format(format).to_string()
}

/// Localized weekday and date. Numeric `dd/MM/yyyy` is used when the Windows
/// calendar API is unavailable.
fn clock_date(now: &chrono::DateTime<Local>, settings: &ClockSettings) -> String {
    let system = system_time(now);
    let locale = locale_name(crate::strings::language());
    let format = if settings.weekday {
        w!("dddd, dd/MM/yyyy")
    } else {
        w!("dd/MM/yyyy")
    };
    let mut buffer = [0u16; 128];
    let count = unsafe {
        GetDateFormatEx(
            locale
                .as_ref()
                .map_or(PCWSTR::null(), |locale| PCWSTR(locale.as_ptr())),
            ENUM_DATE_FORMATS_FLAGS(0),
            Some(&system),
            format,
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    if count > 0 {
        return String::from_utf16_lossy(&buffer[..(count as usize).min(buffer.len())]);
    }
    if settings.weekday {
        now.format("%A, %d/%m/%Y").to_string()
    } else {
        now.format("%d/%m/%Y").to_string()
    }
}

fn system_time(now: &chrono::DateTime<Local>) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: now.year() as u16,
        wMonth: now.month() as u16,
        wDayOfWeek: now.weekday().num_days_from_sunday() as u16,
        wDay: now.day() as u16,
        wHour: now.hour() as u16,
        wMinute: now.minute() as u16,
        wSecond: now.second() as u16,
        wMilliseconds: now.timestamp_subsec_millis() as u16,
    }
}

fn locale_name(language: Language) -> Option<HSTRING> {
    let name = match language {
        Language::Auto => None,
        Language::Es => Some("es-ES"),
        Language::En => Some("en-US"),
        Language::Fr => Some("fr-FR"),
        Language::Zh => Some("zh-CN"),
        Language::Hi => Some("hi-IN"),
        Language::Ar => Some("ar-SA"),
        Language::Bn => Some("bn-BD"),
        Language::Pt => Some("pt-PT"),
        Language::Vi => Some("vi-VN"),
    }?;
    Some(HSTRING::from(name))
}

/// Average brightness of the top-centre of the wallpaper preview (0 dark to 1
/// bright), where the clock sits. The preview is bounded, so this is a hint,
/// not a colour picker.
fn wallpaper_luminance(hwnd: HWND) -> Option<f32> {
    let image = imagery::wallpaper_preview(hwnd.0 as isize)?;
    if image.width == 0 || image.height == 0 {
        return None;
    }
    let x0 = image.width * 3 / 10;
    let x1 = (image.width * 7 / 10).max(x0 + 1);
    let y1 = (image.height / 5).max(1);
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in 0..y1 {
        for x in x0..x1 {
            let offset = ((y * image.width + x) * 4) as usize;
            let Some(pixel) = image.bgra.get(offset..offset + 4) else {
                continue;
            };
            if pixel[3] < 32 {
                continue;
            }
            sum += 0.0722 * f64::from(pixel[0])
                + 0.7152 * f64::from(pixel[1])
                + 0.2126 * f64::from(pixel[2]);
            count += 1;
        }
    }
    (count > 0).then(|| (sum / (count as f64 * 255.0)) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_settings_reflect_the_saved_preferences() {
        let config = muelle_config::Config {
            desktop_clock_weekday: false,
            desktop_clock_24_hour: false,
            desktop_clock_seconds: true,
            desktop_clock_font_size: 80,
            desktop_clock_opacity: 55,
            desktop_clock_offset_x: 12,
            desktop_clock_offset_y: -8,
            ..Default::default()
        };
        let settings = ClockSettings::from_config(&config, Some("27°C".into()));
        assert!(!settings.weekday);
        assert!(!settings.format_24_hour);
        assert!(settings.seconds);
        assert_eq!(settings.font_size, 80);
        assert_eq!(settings.opacity, 55);
        assert_eq!(settings.offset_x, 12);
        assert_eq!(settings.offset_y, -8);
        assert_eq!(settings.weather.as_deref(), Some("27°C"));
    }

    #[test]
    fn out_of_range_clock_preferences_are_clamped_on_load() {
        let config = muelle_config::Config {
            desktop_clock_font_size: 500,
            desktop_clock_opacity: 1,
            desktop_clock_offset_x: 99_999,
            ..Default::default()
        };
        let config = config.sanitized();
        assert_eq!(
            config.desktop_clock_font_size,
            muelle_config::DESKTOP_CLOCK_FONT_RANGE.1
        );
        assert_eq!(
            config.desktop_clock_opacity,
            muelle_config::DESKTOP_CLOCK_OPACITY_RANGE.0
        );
        assert_eq!(
            config.desktop_clock_offset_x,
            muelle_config::DESKTOP_CLOCK_OFFSET_RANGE.1
        );
    }
}
