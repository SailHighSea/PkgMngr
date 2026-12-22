//! One PkgMngr per user, whichever folder it is started from: the copy holding a named
//! mutex is the one.

use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
    System::Threading::CreateMutexW,
    UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND},
};

/// Held for as long as the app runs; Windows lets go of it when the process ends.
pub struct Instance(#[allow(dead_code)] OwnedHandle);

pub fn name() -> String {
    let user: String = std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect();
    format!(r"Local\pkgmngr-instance-{user}")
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

/// For when the running copy cannot be asked to show itself.
pub fn say_already_running() {
    let text = wide("PkgMngr is already running. Open it from its window or its tray icon.");
    let title = wide("PkgMngr");
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
}

#[cfg(test)]
mod tests {
    use super::*;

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
