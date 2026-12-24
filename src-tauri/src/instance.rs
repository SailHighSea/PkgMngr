//! One PkgMngr per user, whichever folder it is started from: the copy holding a named
//! mutex is the one.

use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS},
    Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
    System::{
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken},
    },
    UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND},
};

/// Held for as long as the app runs; Windows lets go of it when the process ends.
pub struct Instance(#[allow(dead_code)] OwnedHandle);

/// The user's SID and the sign-in session, `S-1-5-…-2`. The mutex and the link pipe are
/// both named by it, so they match each other and never another user's or session's.
pub fn scope() -> String {
    let mut session = 0;
    // SAFETY: the out-pointer is valid.
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    // The name is only for a Windows that will not say who is asking.
    let user = sid().unwrap_or_else(|| std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect());
    format!("{user}-{session}")
}

fn sid() -> Option<String> {
    // SAFETY: the out-pointers are valid and the buffer's size is passed with it; it is of
    // `u64` so that TOKEN_USER is aligned. The token is closed by OwnedHandle, and the text
    // is read up to its NUL before being freed.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let token = OwnedHandle::from_raw_handle(token);
        let mut buffer = [0u64; 32];
        let mut length = 0;
        if GetTokenInformation(token.as_raw_handle(), TokenUser, buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, &mut length) == 0 {
            return None;
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text: *mut u16 = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return None;
        }
        let length = (0..).take_while(|&at| *text.add(at) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Some(sid)
    }
}

pub fn name() -> String {
    format!(r"Local\pkgmngr-instance-{}", scope())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// `None` while another copy holds `name`. That includes one run as administrator, whose
/// mutex a normal process is not allowed to open at all.
fn claim(name: &str) -> Option<Instance> {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated; no security attributes are passed.
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    // SAFETY: read straight after the call that sets it.
    let taken = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    // SAFETY: the handle is new and owned by nothing else.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    (!taken).then_some(Instance(handle))
}

/// As `claim`, giving a copy that is closing (a restart) up to `wait` to be gone.
pub fn claim_within(name: &str, wait: Duration) -> Option<Instance> {
    let start = Instant::now();
    loop {
        let claimed = claim(name);
        if claimed.is_some() || start.elapsed() >= wait {
            return claimed;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// A message box, for when there is no window to say it in.
fn say(text: &str, icon: u32) {
    let (text, title) = (wide(text), wide("PkgMngr"));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | icon | MB_SETFOREGROUND) };
}

/// For when the running copy cannot be asked to show itself.
pub fn say_already_running() {
    say("PkgMngr is already running. Open it from its window or its tray icon.", MB_ICONINFORMATION);
}

/// Whether the answer to "which WebView2 is installed?" means that none is.
pub fn no_webview<E>(version: &Result<String, E>) -> bool {
    !matches!(version, Ok(found) if !found.is_empty())
}

pub fn say_no_webview() {
    say(
        "PkgMngr needs the Microsoft Edge WebView2 Runtime, which is not installed.\n\nGet it from https://developer.microsoft.com/microsoft-edge/webview2/ and start PkgMngr again.",
        MB_ICONERROR,
    );
}

pub fn say_cannot_start(why: &str) {
    say(&format!("PkgMngr could not start.\n\n{why}"), MB_ICONERROR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_and_the_link_pipe_share_a_scope() {
        let scope = scope();
        assert!(scope.starts_with("S-1-") && scope.rsplit('-').next().unwrap().parse::<u32>().is_ok(), "{scope}");
        assert!(name().ends_with(&scope) && crate::links::pipe_name().ends_with(&scope));
    }

    #[test]
    fn a_missing_webview_is_noticed() {
        assert!(no_webview::<()>(&Err(())));
        assert!(no_webview::<()>(&Ok(String::new())));
        assert!(!no_webview::<()>(&Ok("130.0.0.0".into())));
    }

    #[test]
    fn only_one_copy_at_a_time() {
        let name = format!(r"Local\pkgmngr-test-instance-{}", std::process::id());
        let first = claim_within(&name, Duration::ZERO);
        assert!(first.is_some());
        assert!(claim_within(&name, Duration::ZERO).is_none(), "a second copy is turned away");
        // A restart: the old copy goes while the new one waits.
        let closing = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        assert!(claim_within(&name, Duration::from_secs(5)).is_some());
        closing.join().unwrap();
    }
}
