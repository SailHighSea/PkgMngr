//! The icon beside the clock, its menu, and the "updates available" notification.

use pkgmngr_core::i18n::tr;
use std::{
    sync::{
        atomic::{AtomicIsize, AtomicU32, Ordering},
        OnceLock,
    },
    thread,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW},
        WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, RegisterClassW,
            RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, MF_SEPARATOR, MF_STRING, MSG, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_LBUTTONUP,
            WM_RBUTTONUP, WM_USER, WNDCLASSW,
        },
    },
};

/// What was asked for from the icon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    Open,
    Updates,
    Check,
    Exit,
}

const CALLBACK: u32 = WM_APP + 1;
/// A click on the notification (`NIN_BALLOONUSERCLICK`).
const NOTE_CLICKED: u32 = WM_USER + 5;
/// The exe's own icon, under the number `tauri-build` gives it.
const APP_ICON: usize = 32512;

static HANDLER: OnceLock<Box<dyn Fn(Ask) + Send + Sync>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Sent when Explorer restarts, which forgets every icon.
static TASKBAR: AtomicU32 = AtomicU32::new(0);

/// Puts as much of `text` as fits into a fixed field, leaving the closing NUL.
fn fill(field: &mut [u16], text: &str) {
    let room = field.len() - 1;
    let mut length = 0;
    for c in text.chars() {
        let mut units = [0; 2];
        let units = c.encode_utf16(&mut units);
        if length + units.len() > room {
            break;
        }
        field[length..length + units.len()].copy_from_slice(units);
        length += units.len();
    }
    field[length..].fill(0);
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    // SAFETY: a plain C structure, for which all zeroes is empty.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data
}

fn add(window: HWND) {
    let mut icon = data(window);
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    icon.uCallbackMessage = CALLBACK;
    // SAFETY: the number stands for a resource, as LoadIconW allows.
    icon.hIcon = unsafe { LoadIconW(GetModuleHandleW(std::ptr::null()), APP_ICON as *const u16) };
    fill(&mut icon.szTip, "PkgMngr");
    // SAFETY: the structure is complete and its size is set.
    unsafe { Shell_NotifyIconW(NIM_ADD, &icon) };
}

pub fn remove() {
    let window = WINDOW.load(Ordering::SeqCst) as HWND;
    if !window.is_null() {
        // SAFETY: as above.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &data(window)) };
    }
}

/// Shown by Windows as a notification; clicking it opens Updates.
pub fn notify(title: &str, text: &str) {
    let window = WINDOW.load(Ordering::SeqCst) as HWND;
    if window.is_null() {
        return;
    }
    let mut note = data(window);
    note.uFlags = NIF_INFO;
    note.dwInfoFlags = NIIF_INFO;
    fill(&mut note.szInfoTitle, title);
    fill(&mut note.szInfo, text);
    // SAFETY: as above.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &note) };
}

fn menu(window: HWND) -> Option<Ask> {
    let entries = [(1, tr("Open PkgMngr"), Ask::Open), (2, tr("Check for updates"), Ask::Check), (3, tr("Exit"), Ask::Exit)];
    // SAFETY: the texts are NUL-terminated and copied by Windows; the menu is destroyed here.
    unsafe {
        let menu = CreatePopupMenu();
        for (number, title, ask) in &entries {
            if *ask == Ask::Exit {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            }
            let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
            AppendMenuW(menu, MF_STRING, *number, title.as_ptr());
        }
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Without this the menu stays when something else is clicked.
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, window, std::ptr::null()) as usize;
        DestroyMenu(menu);
        entries.iter().find(|e| e.0 == chosen).map(|e| e.2)
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ask = match (message, lparam as u32) {
        (CALLBACK, WM_LBUTTONUP) => Some(Ask::Open),
        (CALLBACK, WM_RBUTTONUP) => menu(window),
        (CALLBACK, NOTE_CLICKED) => Some(Ask::Updates),
        _ => None,
    };
    if let (Some(ask), Some(handler)) = (ask, HANDLER.get()) {
        handler(ask);
    }
    if message != 0 && message == TASKBAR.load(Ordering::SeqCst) {
        add(window);
    }
    DefWindowProcW(window, message, wparam, lparam)
}

/// Shows the icon. It has a thread and a window of its own, never seen.
pub fn start(handler: impl Fn(Ask) + Send + Sync + 'static) {
    if HANDLER.set(Box::new(handler)).is_err() {
        return;
    }
    thread::spawn(|| {
        let class: Vec<u16> = "PkgMngrTray".encode_utf16().chain([0]).collect();
        let restarted: Vec<u16> = "TaskbarCreated".encode_utf16().chain([0]).collect();
        // SAFETY: the strings are NUL-terminated, the class outlives the window, and the
        // message loop runs on the thread that made the window.
        unsafe {
            TASKBAR.store(RegisterWindowMessageW(restarted.as_ptr()), Ordering::SeqCst);
            let instance = GetModuleHandleW(std::ptr::null());
            let mut kind: WNDCLASSW = std::mem::zeroed();
            kind.lpfnWndProc = Some(handle);
            kind.hInstance = instance;
            kind.lpszClassName = class.as_ptr();
            RegisterClassW(&kind);
            let window =
                CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
            if window.is_null() {
                return;
            }
            WINDOW.store(window as isize, Ordering::SeqCst);
            add(window);
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_to_fit_without_splitting_a_character() {
        let mut field = [1u16; 5];
        fill(&mut field, "abcdef");
        assert_eq!(field, [97, 98, 99, 100, 0]);
        fill(&mut field, "abc😀");
        assert_eq!(field, [97, 98, 99, 0, 0]);
    }
}
