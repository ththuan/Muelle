//! Quick app search: a small native window with a real edit control, opened
//! from the Dock's menu or with Ctrl+Alt+Space. It lists Start Menu shortcuts
//! and the apps already pinned to Muelle; typing filters, Enter opens.
//!
//! The UI thread already owns an OLE apartment. The window is reused and only
//! the visible list is rebuilt as the user types.

use std::{
    cell::Cell,
    ffi::c_void,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use muelle_shell::{launcher, names, tracker};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DwmSetWindowAttribute,
            },
            Gdi::{
                BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
                DEFAULT_CHARSET, DeleteObject, EndPaint, FillRect, HBRUSH, HDC, HFONT, HGDIOBJ,
                OUT_DEFAULT_PRECIS, PAINTSTRUCT, SetBkColor, SetTextColor,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP},
            WindowsAndMessaging::{
                CallWindowProcW, CreateWindowExW, DefWindowProcW, ES_AUTOHSCROLL, GWLP_USERDATA,
                GWLP_WNDPROC, GetClientRect, GetParent, GetWindowLongPtrW, GetWindowTextW, HMENU,
                HWND_TOPMOST, IsWindowVisible, LB_ADDSTRING, LB_GETCOUNT, LB_GETCURSEL,
                LB_RESETCONTENT, LB_SETCURSEL, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, PostMessageW,
                RegisterClassW, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SendMessageW,
                SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
                WA_INACTIVE, WINDOW_STYLE, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_COMMAND,
                WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
                WM_PAINT, WM_SETFONT, WM_SIZE, WNDCLASSW, WS_CHILD, WS_EX_TOOLWINDOW,
                WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};

const EDIT_ID: i32 = 101;
const LIST_ID: i32 = 102;
const LAUNCH_MESSAGE: u32 = WM_APP + 71;
const EN_CHANGE: u16 = 0x0300;
const LBN_DBLCLK: u16 = 2;
/// `EM_SETCUEBANNER` is not exposed by this metadata version.
const EM_SETCUEBANNER: u32 = 0x1501;
const MAX_RESULTS: usize = 250;
const RESCAN_AFTER: Duration = Duration::from_secs(120);

thread_local! {
    static SPOTLIGHT: Cell<isize> = const { Cell::new(0) };
}

struct Entry {
    name: String,
    /// What ShellExecute opens: a shortcut path or `shell:AppsFolder\...`.
    target: String,
    /// Lowercase name used for filtering.
    search: String,
}

struct State {
    edit: HWND,
    list: HWND,
    edit_original: isize,
    dark: bool,
    brush: HBRUSH,
    edit_font: HFONT,
    list_font: HFONT,
    apps: Vec<Entry>,
    filtered: Vec<usize>,
    scanned_at: Option<Instant>,
}

/// Shows quick search, rescanning the Start menu at most every two minutes.
pub fn show(pinned: &[String]) {
    let hwnd = ensure_window();
    if hwnd.0.is_null() {
        return;
    }
    let (edit, stale) = {
        let Some(state) = (unsafe { state_of(hwnd) }) else {
            return;
        };
        (
            state.edit,
            state
                .scanned_at
                .is_none_or(|at| at.elapsed() > RESCAN_AFTER),
        )
    };
    if stale {
        let mut apps = installed_apps();
        merge_pinned(&mut apps, pinned);
        if let Some(state) = unsafe { state_of(hwnd) } {
            state.apps = apps;
            state.scanned_at = Some(Instant::now());
        }
    }
    // Clearing the edit control sends EN_CHANGE when it was not empty; do the
    // filter explicitly so a fresh scan is visible even with an empty query.
    let _ = unsafe { SetWindowTextW(edit, PCWSTR::null()) };
    refresh_filter(hwnd);
    position(hwnd);
    // SAFETY: Our own live window; showing it is the point of this call.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(edit));
    }
}

pub fn hide() {
    let hwnd = HWND(SPOTLIGHT.with(Cell::get) as *mut _);
    if !hwnd.0.is_null() && unsafe { IsWindowVisible(hwnd).as_bool() } {
        // SAFETY: Our own live window.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn send(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: Callers pass messages and payloads that belong to our controls.
    unsafe { SendMessageW(hwnd, message, Some(wparam), Some(lparam)) }
}

fn ensure_window() -> HWND {
    let existing = HWND(SPOTLIGHT.with(Cell::get) as *mut _);
    if !existing.0.is_null() {
        return existing;
    }
    let Ok(hwnd) = create_window() else {
        return HWND::default();
    };
    SPOTLIGHT.with(|slot| slot.set(hwnd.0 as isize));
    hwnd
}

fn create_window() -> windows::core::Result<HWND> {
    let class = w!("MuelleSpotlight");
    // SAFETY: A standard popup class for the search window.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let wndclass = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        let _ = RegisterClassW(&wndclass);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class,
            w!("Muelle search"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let light = crate::appearance::light();
        let dark_mode = BOOL::from(!light);
        let corners = DWMWCP_ROUND;
        // SAFETY: Read by DWM for this live window; each value is the size of
        // the attribute's documented output type.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_mode).cast(),
            size_of::<BOOL>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            size_of::<i32>() as u32,
        );
        let scale = muelle_shell::system::primary_monitor().map_or(1.0, |monitor| monitor.scale);
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let edit_font = create_font((18.0 * scale) as i32, dpi, 400);
        let list_font = create_font((15.0 * scale) as i32, dpi, 400);
        let edit = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            0,
            0,
            Some(hwnd),
            Some(HMENU(EDIT_ID as isize as *mut c_void)),
            Some(instance.into()),
            None,
        )?;
        let list = CreateWindowExW(
            Default::default(),
            w!("LISTBOX"),
            PCWSTR::null(),
            WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | WINDOW_STYLE((LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32),
            0,
            0,
            0,
            0,
            Some(hwnd),
            Some(HMENU(LIST_ID as isize as *mut c_void)),
            Some(instance.into()),
            None,
        )?;
        send(edit, WM_SETFONT, WPARAM(edit_font.0 as usize), LPARAM(1));
        send(list, WM_SETFONT, WPARAM(list_font.0 as usize), LPARAM(1));
        let state = Box::new(State {
            edit,
            list,
            edit_original: 0,
            dark: !light,
            brush: CreateSolidBrush(if light {
                COLORREF(0x00F7F7F7)
            } else {
                COLORREF(0x00202020)
            }),
            edit_font,
            list_font,
            apps: Vec::new(),
            filtered: Vec::new(),
            scanned_at: None,
        });
        let state = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
        // SAFETY: `state` was just allocated and stored on this window; it is
        // only freed when the window is destroyed.
        let state = unsafe { &mut *state };
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as isize);
        state.edit_original = old;
        let cue = HSTRING::from(crate::strings::text().find_app_hint);
        let _ = send(
            edit,
            EM_SETCUEBANNER,
            WPARAM(1),
            LPARAM(cue.as_ptr() as isize),
        );
        Ok(hwnd)
    }
}

fn create_font(height: i32, dpi: i32, weight: i32) -> HFONT {
    let height = -(height * dpi / 96).max(1);
    // SAFETY: A standard font request; the handle is deleted when the window
    // is destroyed.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    }
}

fn position(hwnd: HWND) {
    let Some(monitor) = muelle_shell::system::primary_monitor() else {
        return;
    };
    let scale = monitor.scale.max(0.5);
    let width = (640.0 * scale) as i32;
    let height = (440.0 * scale) as i32;
    let left = monitor.screen.left + ((monitor.screen.right - monitor.screen.left - width) / 2);
    let top =
        monitor.screen.top + ((monitor.screen.bottom - monitor.screen.top) as f32 * 0.16) as i32;
    // SAFETY: Our own live window.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            left,
            top,
            width,
            height,
            SWP_NOACTIVATE,
        );
    }
}

fn installed_apps() -> Vec<Entry> {
    let mut entries = Vec::new();
    for root in start_menu_roots() {
        collect_apps(&root, 0, &mut entries);
    }
    entries.sort_by(|a, b| a.search.cmp(&b.search));
    entries.dedup_by(|a, b| a.search == b.search);
    entries
}

fn start_menu_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(programdata) = std::env::var_os("ProgramData") {
        roots.push(PathBuf::from(programdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    roots.retain(|root| root.is_dir());
    roots
}

fn collect_apps(folder: &Path, depth: u8, entries: &mut Vec<Entry>) {
    if depth > 6 {
        return;
    }
    let Ok(items) = std::fs::read_dir(folder) else {
        return;
    };
    for item in items.flatten() {
        let path = item.path();
        if path.is_dir() {
            collect_apps(&path, depth + 1, entries);
            continue;
        }
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            continue;
        };
        if !matches!(
            extension.to_ascii_lowercase().as_str(),
            "lnk" | "url" | "appref-ms"
        ) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let search = stem.to_lowercase();
        if [
            "uninstall",
            "readme",
            "help",
            "license",
            "website",
            "release notes",
        ]
        .iter()
        .any(|word| search.contains(word))
        {
            continue;
        }
        entries.push(Entry {
            name: stem.to_owned(),
            target: path.to_string_lossy().into_owned(),
            search,
        });
    }
}

fn merge_pinned(entries: &mut Vec<Entry>, pinned: &[String]) {
    for id in pinned {
        if !(tracker::is_program(id) || tracker::is_shortcut(id) || id.starts_with("shell:")) {
            continue;
        }
        if entries
            .iter()
            .any(|entry| entry.target.eq_ignore_ascii_case(id))
        {
            continue;
        }
        let name = names::display_name(id);
        if name.is_empty() {
            continue;
        }
        let search = name.to_lowercase();
        if entries.iter().any(|entry| entry.search == search) {
            continue;
        }
        entries.push(Entry {
            search,
            name,
            target: id.clone(),
        });
    }
    entries.sort_by(|a, b| a.search.cmp(&b.search));
}

fn refresh_filter(hwnd: HWND) {
    let Some(state) = (unsafe { state_of(hwnd) }) else {
        return;
    };
    let mut buffer = [0u16; 256];
    // SAFETY: The buffer length matches what the call is allowed to write.
    let length = unsafe { GetWindowTextW(state.edit, &mut buffer) }.max(0) as usize;
    let query = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]).to_lowercase();
    state.filtered.clear();
    for (index, entry) in state.apps.iter().enumerate() {
        if query.is_empty() || entry.search.contains(&query) {
            state.filtered.push(index);
            if state.filtered.len() >= MAX_RESULTS {
                break;
            }
        }
    }
    let _ = send(state.list, LB_RESETCONTENT, WPARAM(0), LPARAM(0));
    for &index in &state.filtered {
        let text = HSTRING::from(state.apps[index].name.as_str());
        let _ = send(
            state.list,
            LB_ADDSTRING,
            WPARAM(0),
            LPARAM(text.as_ptr() as isize),
        );
    }
    if !state.filtered.is_empty() {
        let _ = send(state.list, LB_SETCURSEL, WPARAM(0), LPARAM(0));
    }
}

fn move_selection(hwnd: HWND, delta: isize) {
    let Some(state) = (unsafe { state_of(hwnd) }) else {
        return;
    };
    let count = send(state.list, LB_GETCOUNT, WPARAM(0), LPARAM(0)).0;
    if count <= 0 {
        return;
    }
    let current = send(state.list, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
    let current = if current < 0 { 0 } else { current };
    let next = (current + delta).clamp(0, count - 1);
    let _ = send(state.list, LB_SETCURSEL, WPARAM(next as usize), LPARAM(0));
}

fn launch_selected(hwnd: HWND) {
    let target = {
        let Some(state) = (unsafe { state_of(hwnd) }) else {
            return;
        };
        let selected = send(state.list, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        if selected < 0 {
            return;
        }
        let Some(&index) = state.filtered.get(selected as usize) else {
            return;
        };
        state.apps[index].target.clone()
    };
    if let Err(error) = launcher::open(&target) {
        muelle_shell::log::line(&format!("búsqueda: {error}"));
    }
    hide();
}

unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN {
        let Ok(parent) = (unsafe { GetParent(hwnd) }) else {
            return LRESULT(0);
        };
        match wparam.0 as u16 {
            key if key == VK_RETURN.0 => {
                unsafe {
                    let _ = PostMessageW(Some(parent), LAUNCH_MESSAGE, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            key if key == VK_ESCAPE.0 => {
                unsafe {
                    let _ = ShowWindow(parent, SW_HIDE);
                }
                return LRESULT(0);
            }
            key if key == VK_DOWN.0 => {
                move_selection(parent, 1);
                return LRESULT(0);
            }
            key if key == VK_UP.0 => {
                move_selection(parent, -1);
                return LRESULT(0);
            }
            _ => {}
        }
    }
    let original = unsafe { GetParent(hwnd) }
        .ok()
        .and_then(|parent| unsafe { state_of(parent) })
        .map(|state| state.edit_original)
        .unwrap_or(0);
    unsafe {
        CallWindowProcW(
            std::mem::transmute::<isize, windows::Win32::UI::WindowsAndMessaging::WNDPROC>(
                original,
            ),
            hwnd,
            msg,
            wparam,
            lparam,
        )
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SIZE => {
            if let Some(state) = unsafe { state_of(hwnd) } {
                let mut rect = RECT::default();
                // SAFETY: Valid output for a live window.
                unsafe {
                    let _ = GetClientRect(hwnd, &mut rect);
                }
                let scale = dpi_scale(hwnd);
                let pad = (16.0 * scale) as i32;
                let edit_height = (38.0 * scale) as i32;
                let width = (rect.right - rect.left - pad * 2).max(1);
                let list_top = pad + edit_height + pad / 2;
                // SAFETY: Our own child controls.
                unsafe {
                    let _ = SetWindowPos(
                        state.edit,
                        None,
                        pad,
                        pad,
                        width,
                        edit_height,
                        SWP_NOACTIVATE,
                    );
                    let _ = SetWindowPos(
                        state.list,
                        None,
                        pad,
                        list_top,
                        width,
                        (rect.bottom - rect.top - list_top - pad).max(1),
                        SWP_NOACTIVATE,
                    );
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as i32;
            let notification = (wparam.0 >> 16) as u16;
            if id == EDIT_ID && notification == EN_CHANGE {
                refresh_filter(hwnd);
            } else if id == LIST_ID && notification == LBN_DBLCLK {
                launch_selected(hwnd);
            }
            LRESULT(0)
        }
        LAUNCH_MESSAGE => {
            launch_selected(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            match wparam.0 as u16 {
                key if key == VK_ESCAPE.0 => {
                    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                }
                key if key == VK_RETURN.0 => launch_selected(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_ACTIVATE if (wparam.0 & 0xffff) as u32 == WA_INACTIVE => {
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            LRESULT(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = HDC(wparam.0 as *mut c_void);
            if let Some(state) = unsafe { state_of(hwnd) } {
                // SAFETY: The HDC belongs to this paint message.
                unsafe {
                    SetTextColor(
                        hdc,
                        if state.dark {
                            COLORREF(0x00F0F0F0)
                        } else {
                            COLORREF(0x00202020)
                        },
                    );
                    SetBkColor(
                        hdc,
                        if state.dark {
                            COLORREF(0x00202020)
                        } else {
                            COLORREF(0x00F7F7F7)
                        },
                    );
                }
                return LRESULT(state.brush.0 as isize);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => {
            if let Some(state) = unsafe { state_of(hwnd) } {
                let mut rect = RECT::default();
                // SAFETY: The HDC and brush are valid for this message.
                unsafe {
                    let _ = GetClientRect(hwnd, &mut rect);
                    let _ = FillRect(HDC(wparam.0 as *mut c_void), &rect, state.brush);
                }
                return LRESULT(1);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            if let Some(state) = unsafe { state_of(hwnd) } {
                let mut paint = PAINTSTRUCT::default();
                // SAFETY: The paint structure is filled by BeginPaint.
                unsafe {
                    let hdc = BeginPaint(hwnd, &mut paint);
                    let _ = FillRect(hdc, &paint.rcPaint, state.brush);
                    let _ = EndPaint(hwnd, &paint);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: The state pointer was created by `create_window` and is
            // released exactly once, after the window stops using it.
            unsafe {
                let pointer = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut State;
                if !pointer.is_null() {
                    let state = Box::from_raw(pointer);
                    let _ = DeleteObject(HGDIOBJ(state.brush.0));
                    let _ = DeleteObject(HGDIOBJ(state.edit_font.0));
                    let _ = DeleteObject(HGDIOBJ(state.list_font.0));
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn dpi_scale(hwnd: HWND) -> f32 {
    // SAFETY: A read-only query for a live window.
    unsafe { GetDpiForWindow(hwnd) as f32 / 96.0 }
}

unsafe fn state_of<'a>(hwnd: HWND) -> Option<&'a mut State> {
    // SAFETY: Set by `create_window` and cleared before the window is destroyed.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    (!pointer.is_null()).then(|| unsafe { &mut *pointer })
}
