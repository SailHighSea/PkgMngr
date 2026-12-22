//! Start with Windows, and opening "Add to PkgMngr" links: Windows is told which exe takes `pkgmngr://`, and a
//! second copy started by a link hands it to the window already open, through a named pipe.

use std::{
    collections::hash_map::DefaultHasher,
    fs::{File, OpenOptions},
    hash::{Hash, Hasher},
    io::{Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
    path::Path,
    thread,
    time::Duration,
};

use windows::{
    core::HSTRING,
    Win32::System::Registry::{RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND},
    System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_REJECT_REMOTE_CLIENTS},
    UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY},
};

/// Where the current user's handlers are kept.
pub const KEY: &str = r"Software\Classes\pkgmngr";
/// What Windows starts when the user signs in.
pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

fn set(key: &str, name: &str, value: &str) -> Result<(), String> {
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    // SAFETY: the data is NUL-terminated and its length is given in bytes.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(wide.as_ptr().cast()), (wide.len() * 2) as u32) }
        .ok()
        .map_err(|e| e.to_string())
}

fn get(key: &str, name: &str) -> Option<String> {
    let mut wide = [0u16; 2048];
    let mut bytes = size_of_val(&wide) as u32;
    // SAFETY: the buffer is passed with its size in bytes.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(wide.as_mut_ptr().cast()), Some(&mut bytes)) }
        .ok()
        .ok()?;
    Some(String::from_utf16_lossy(&wide[..(bytes as usize / 2).saturating_sub(1)]))
}

/// Makes `exe` the one that opens the links, or takes that back. Only its own entry is
/// removed: another copy of PkgMngr may have taken over.
pub fn register(key: &str, exe: &Path, on: bool) -> Result<(), String> {
    let open = format!(r"{key}\shell\open\command");
    if on {
        set(key, "", "URL:PkgMngr")?;
        set(key, "URL Protocol", "")?;
        set(&open, "", &command(exe))
    } else if get(&open, "").is_some_and(|c| c.eq_ignore_ascii_case(&command(exe))) {
        // SAFETY: the key's name is NUL-terminated.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) }.ok().map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

/// Starts `exe` in the tray at sign-in, or stops doing so. As with links, only its own
/// entry is removed.
pub fn autostart(key: &str, exe: &Path, on: bool) -> Result<(), String> {
    let command = format!("\"{}\" --tray", exe.display());
    if on {
        set(key, "PkgMngr", &command)
    } else if get(key, "PkgMngr").is_some_and(|c| c.eq_ignore_ascii_case(&command)) {
        // SAFETY: both names are NUL-terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from("PkgMngr")) }.ok().map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

/// One pipe for each copy of the exe, so that another build still opens beside it.
pub fn own_pipe(exe: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    exe.to_string_lossy().to_lowercase().hash(&mut hasher);
    format!("{}-{:x}", pipe_name(), hasher.finish())
}

/// One pipe for each user.
pub fn pipe_name() -> String {
    let user: String = std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect();
    format!(r"\\.\pipe\pkgmngr-links-{user}")
}

/// Hands a link to a running PkgMngr; `false` when there is none to take it.
pub fn forward(pipe: &str, link: &str) -> bool {
    for _ in 0..10 {
        match OpenOptions::new().write(true).open(pipe) {
            Ok(mut open) => {
                // Lets the other copy bring its window to the front.
                // SAFETY: takes no pointers.
                unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                return open.write_all(link.as_bytes()).is_ok();
            }
            // Busy with another link.
            Err(e) if e.raw_os_error() == Some(231) => thread::sleep(Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    false
}

/// Calls `take` with each link handed over. Blocks, so it needs a thread of its own. While
/// another copy holds the pipe it waits, and takes over when that one closes.
pub fn listen(pipe: &str, mut take: impl FnMut(String)) {
    let name: Vec<u16> = pipe.encode_utf16().chain([0]).collect();
    let file = loop {
        // SAFETY: the name is NUL-terminated; no security attributes are passed, so only
        // this user and administrators may write.
        let handle = unsafe { CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_REJECT_REMOTE_CLIENTS, 1, 0, 512, 0, std::ptr::null()) };
        if handle != INVALID_HANDLE_VALUE {
            // SAFETY: the handle is new and owned by nothing else.
            break unsafe { File::from_raw_handle(handle) };
        }
        thread::sleep(Duration::from_secs(2));
    };
    loop {
        let handle = file.as_raw_handle();
        // SAFETY: the handle is the pipe's, and lives as long as `file`.
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
        let mut link = String::new();
        let read = (&file).take(512).read_to_string(&mut link);
        // SAFETY: as above.
        unsafe { DisconnectNamedPipe(handle) };
        if connected && read.is_ok() && !link.is_empty() {
            take(link);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_link_reaches_the_copy_that_is_open() {
        let pipe = format!(r"\\.\pipe\pkgmngr-test-{}", std::process::id());
        assert!(!forward(&pipe, "pkgmngr://add/a/b"), "nothing is listening yet");
        let (send, links) = mpsc::channel();
        let name = pipe.clone();
        thread::spawn(move || listen(&name, |link| send.send(link).unwrap()));
        for link in ["pkgmngr://add/owner/one", "pkgmngr://add/owner/two"] {
            let sent = (0..50).any(|_| forward(&pipe, link) || {
                thread::sleep(Duration::from_millis(20));
                false
            });
            assert!(sent);
            assert_eq!(links.recv_timeout(Duration::from_secs(5)).unwrap(), link);
        }
    }

    #[test]
    fn the_command_quotes_the_exe_and_the_link() {
        assert_eq!(command(Path::new(r"D:\My Apps\PkgMngr.exe")), "\"D:\\My Apps\\PkgMngr.exe\" \"%1\"");
    }

    /// Writes a throwaway key and removes it: `cargo test -p pkgmngr registers_and_removes -- --ignored`.
    #[test]
    #[ignore = "writes to the registry"]
    fn registers_and_removes_its_own_entry() {
        let key = format!(r"Software\Classes\pkgmngr-test-{}", std::process::id());
        let open = format!(r"{key}\shell\open\command");
        let (mine, other) = (Path::new(r"C:\a\PkgMngr.exe"), Path::new(r"C:\b\PkgMngr.exe"));
        register(&key, mine, true).unwrap();
        assert_eq!(get(&open, ""), Some(command(mine)));
        register(&key, other, false).unwrap();
        assert!(get(&open, "").is_some(), "another copy's entry stays");
        register(&key, mine, false).unwrap();
        assert_eq!(get(&key, ""), None);

        autostart(&key, mine, true).unwrap();
        autostart(&key, other, false).unwrap();
        assert_eq!(get(&key, "PkgMngr"), Some("\"C:\\a\\PkgMngr.exe\" --tray".into()));
        autostart(&key, mine, false).unwrap();
        assert_eq!(get(&key, "PkgMngr"), None);
        // SAFETY: the throwaway key made above.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)) }.ok().unwrap();
    }
}
