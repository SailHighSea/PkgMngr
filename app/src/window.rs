//! The Windows backdrop, which Slint has no setting for.

use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{FILETIME, HWND, SYSTEMTIME},
    Graphics::Dwm::{
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    },
    System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    UI::{
        Controls::MARGINS,
        WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, GWL_STYLE, SPI_GETCLIENTAREAANIMATION, SWP_FRAMECHANGED, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_SYSMENU,
        },
    },
};

/// Whether Windows has animations on; on if it will not say.
pub fn animations() -> bool {
    let mut on: i32 = 1;
    // SAFETY: the call writes one BOOL to the place given, which outlives it.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

fn handle(window: &slint::Window) -> Option<HWND> {
    match window.window_handle().window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    }
}

fn set(hwnd: HWND, attribute: u32, value: i32) -> bool {
    // SAFETY: the value outlives the call and its size is given with it.
    unsafe { DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), size_of::<i32>() as u32) >= 0 }
}

/// Windows draws its own caption buttons through a see-through frame, under ours. Without
/// the system menu style it has none to draw.
fn drop_system_buttons(hwnd: HWND) {
    // SAFETY: a live window of this process; only its style bits change.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_SYSMENU as isize));
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// `material` is 0 Acrylic, 1 Mica, 2 Mica Alt, 3 Solid. Says what Windows answered.
pub fn backdrop(window: &slint::Window, material: i32, dark: bool) -> String {
    let Some(hwnd) = handle(window) else { return "no window handle yet".into() };
    let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    // SAFETY: a live window of this process and margins that outlive the call.
    let framed = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) } >= 0;
    drop_system_buttons(hwnd);
    set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, DWMWCP_ROUND);
    set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, i32::from(dark));
    let kind = match material {
        0 => 3, // transient window: Acrylic
        1 => 2, // main window: Mica
        2 => 4, // tabbed window: Mica Alt
        _ => 1, // none
    };
    let accepted = set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE as u32, kind);
    format!("backdrop {}, frame {}", if accepted { "accepted" } else { "refused" }, if framed { "ok" } else { "refused" })
}

/// Seconds since 1970 as this computer's date (year, month, day), hour and minute.
pub fn local(seconds: u64) -> ((u16, u16, u16), u16, u16) {
    // Windows counts 100 ns steps from 1601.
    let ticks = seconds.saturating_add(11_644_473_600).saturating_mul(10_000_000);
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    // SAFETY: plain C structures, for which all zeroes is empty; all pointers are valid,
    // and no time zone given means the one in use.
    let time = unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut here: SYSTEMTIME = std::mem::zeroed();
        FileTimeToSystemTime(&file, &mut utc);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here);
        here
    };
    ((time.wYear, time.wMonth, time.wDay), time.wHour, time.wMinute)
}

/// The window a file dialog should sit on; 0 when there is none yet.
pub fn owner(window: &slint::Window) -> isize {
    handle(window).map_or(0, |h| h as isize)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_becomes_a_local_date() {
        // Noon UTC is the same date, or the next, in every time zone.
        let (date, hour, minute) = super::local(43_200);
        assert!(date == (1970, 1, 1) || date == (1970, 1, 2));
        assert!(hour < 24 && minute < 60);
    }
}
