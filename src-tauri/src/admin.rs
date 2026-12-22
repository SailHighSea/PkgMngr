//! Whether the app is elevated, and starting an elevated copy of it.

use std::{
    io,
    mem::size_of,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub fn is_elevated() -> bool {
    // SAFETY: the out-pointers are valid, the size matches the buffer, and the token
    // handle is closed once by OwnedHandle.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let token = OwnedHandle::from_raw_handle(token);
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut length = 0;
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&raw mut elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        ) != 0
            && elevation.TokenIsElevated != 0
    }
}

/// Asks Windows to start this exe as administrator. Fails if the prompt is declined.
pub fn start_elevated() -> io::Result<()> {
    let exe: Vec<u16> = std::env::current_exe()?.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
    // So that the new copy does not just show this one and leave.
    let restart: Vec<u16> = "--restart".encode_utf16().chain([0]).collect();
    // SAFETY: the strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), exe.as_ptr(), restart.as_ptr(), null(), SW_SHOWNORMAL)
    };
    // Values up to 32 are error codes.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
