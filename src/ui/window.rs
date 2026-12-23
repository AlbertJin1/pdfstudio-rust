//! What egui does not offer for the main window: its real place on the screens, and keeping the screens awake.

use std::sync::atomic::{AtomicIsize, Ordering};

static MAIN: AtomicIsize = AtomicIsize::new(0);

pub fn attach(hwnd: isize) {
    MAIN.store(hwnd, Ordering::Relaxed);
}

#[cfg(windows)]
mod native {
    use super::*;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow};
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect, GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, IsZoomed, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT};

    fn main() -> Option<HWND> {
        let hwnd = MAIN.load(Ordering::Relaxed) as HWND;
        (!hwnd.is_null()).then_some(hwnd)
    }

    fn sides(r: RECT) -> [i32; 4] {
        [r.left, r.top, r.right, r.bottom]
    }

    fn screen(hwnd: HWND) -> RECT {
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<MONITORINFO>() as u32;
        unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
        info.rcMonitor
    }

    /// Left, top, right and bottom of the screens the app is not on, wide ones first.
    pub fn other_screens() -> Vec<[i32; 4]> {
        unsafe extern "system" fn add(_: HMONITOR, _: HDC, rect: *mut RECT, list: LPARAM) -> windows_sys::core::BOOL {
            unsafe { (*(list as *mut Vec<[i32; 4]>)).push(sides(*rect)) };
            1
        }
        let mut all: Vec<[i32; 4]> = Vec::new();
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(add), &raw mut all as LPARAM) };
        if off_screen() {
            // Scripted runs show the slides where nobody sees them.
            return vec![[-9000, 0, -7080, 1080]];
        }
        let own = main().map(|h| sides(screen(h)));
        all.retain(|s| Some(*s) != own);
        all.sort_by_key(|s| s[2] - s[0] < s[3] - s[1]);
        all
    }

    /// Puts another window of the app exactly over a screen.
    pub fn cover(title: &str, to: [i32; 4]) {
        let name: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), name.as_ptr());
            let mut owner = 0;
            if hwnd.is_null() || GetWindowThreadProcessId(hwnd, &mut owner) == 0 || owner != GetCurrentProcessId() {
                return;
            }
            let mut now: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut now);
            if sides(now) != to {
                SetWindowPos(hwnd, HWND_TOPMOST, to[0], to[1], to[2] - to[0], to[3] - to[1], SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }

    /// The screens stay on and the computer awake.
    pub fn keep_awake(on: bool) {
        unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
    }

    /// Windows changes the size without its own animation.
    pub fn quick(on: bool) {
        let (Some(hwnd), value) = (main(), i32::from(on)) else { return };
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&raw const value).cast(), 4) };
    }

    /// A maximized window gets its normal size on the screen it is on, not on the one it once came from.
    pub fn stay_on_screen() {
        let Some(hwnd) = main() else { return };
        unsafe {
            let mut place: WINDOWPLACEMENT = std::mem::zeroed();
            place.length = size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(hwnd, &mut place) == 0 {
                return;
            }
            let info = |m: HMONITOR| {
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                GetMonitorInfoW(m, &mut info);
                info.rcWork
            };
            let normal = place.rcNormalPosition;
            let (from, to) = (MonitorFromRect(&normal, MONITOR_DEFAULTTONEAREST), MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
            if from == to {
                return;
            }
            let work = info(to);
            let (w, h) = ((normal.right - normal.left).min(work.right - work.left), (normal.bottom - normal.top).min(work.bottom - work.top));
            let (x, y) = (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2);
            place.rcNormalPosition = RECT { left: x, top: y, right: x + w, bottom: y + h };
            place.showCmd = SW_SHOWMAXIMIZED as u32;
            SetWindowPlacement(hwnd, &place);
        }
    }

    /// For the log of scripted test runs: the window, what is drawn of it, and its screen.
    pub fn describe() -> String {
        let Some(hwnd) = main() else { return "no window".into() };
        let (mut window, mut client): (RECT, RECT) = unsafe { std::mem::zeroed() };
        unsafe {
            GetWindowRect(hwnd, &mut window);
            GetClientRect(hwnd, &mut client);
        }
        let slides = unsafe {
            let name: Vec<u16> = "PDF Studio slides\0".encode_utf16().collect();
            let hwnd = FindWindowW(std::ptr::null(), name.as_ptr());
            let (mut at, mut inner): (RECT, RECT) = std::mem::zeroed();
            GetWindowRect(hwnd, &mut at);
            GetClientRect(hwnd, &mut inner);
            if hwnd.is_null() { String::new() } else { format!(" slides={:?} client={}x{}", sides(at), inner.right, inner.bottom) }
        };
        format!("window={:?} client={}x{} screen={:?} maximized={}{slides}", sides(window), client.right, client.bottom, sides(screen(hwnd)), unsafe { IsZoomed(hwnd) } != 0)
    }
}

#[cfg(windows)]
pub use native::*;

/// True in scripted runs that stay off the screens, where nothing may cover what somebody is doing.
pub fn off_screen() -> bool {
    cfg!(feature = "uidriver") && std::env::var_os("PDFSTUDIO_REAL").is_none()
}
