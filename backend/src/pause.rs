//! Pausing and resuming Windows Update. Writing needs administrator rights.

use std::time::{SystemTime, UNIX_EPOCH};

use pkgmngr_core::{i18n::trf, pause};
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ},
    },
};

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

fn read(root: HKEY, key: &str) -> Option<String> {
    let mut wide = [0u16; 64];
    let mut bytes = std::mem::size_of_val(&wide) as u32;
    // SAFETY: the buffer is passed with its size in bytes; the strings outlive the call.
    unsafe { RegGetValueW(root, &HSTRING::from(key), &HSTRING::from(pause::EXPIRY), RRF_RT_REG_SZ, None, Some(wide.as_mut_ptr().cast()), Some(&mut bytes)) }
        .ok()
        .ok()?;
    Some(String::from_utf16_lossy(&wide[..(bytes as usize / 2).saturating_sub(1)]))
}

fn write(root: HKEY, key: &str, name: &str, value: &str) -> Result<(), String> {
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    // SAFETY: the data is NUL-terminated and passed with its length in bytes.
    unsafe { RegSetKeyValueW(root, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(wide.as_ptr().cast()), (wide.len() * 2) as u32) }
        .ok()
        .map_err(|e| e.message())
}

fn set(root: HKEY, key: &str, paused: bool) -> Result<(), String> {
    let done = match paused {
        true => pause::values(now()).iter().try_for_each(|(name, value)| write(root, key, name, value)),
        false => pause::names().try_for_each(|name| {
            // SAFETY: both strings are NUL-terminated and outlive the call.
            let gone = unsafe { RegDeleteKeyValueW(root, &HSTRING::from(key), &HSTRING::from(name)) };
            if gone == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            gone.ok().map_err(|e| e.message())
        }),
    };
    done.map_err(|e| trf("Windows Update was not changed: {}", &[&e]))
}

/// When the pause ends, as Windows holds it, run out or not.
pub fn expiry() -> Option<String> {
    read(HKEY_LOCAL_MACHINE, pause::KEY)
}

/// The day the pause ends, while Windows Update is paused.
pub fn until() -> Option<String> {
    let expiry = read(HKEY_LOCAL_MACHINE, pause::KEY)?;
    pause::until(&expiry, now()).map(str::to_string)
}

/// Pauses until resumed, or resumes.
pub fn change(paused: bool) -> Result<(), String> {
    set(HKEY_LOCAL_MACHINE, pause::KEY, paused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};

    /// On a key of the test's own: the real one is the machine's.
    #[test]
    fn a_pause_is_written_read_and_removed() {
        let key = format!(r"Software\Classes\pkgmngr-pause-test-{}", std::process::id());
        set(HKEY_CURRENT_USER, &key, true).unwrap();
        let expiry = read(HKEY_CURRENT_USER, &key).unwrap();
        assert!(pause::until(&expiry, now()).is_some(), "{expiry}");
        set(HKEY_CURRENT_USER, &key, false).unwrap();
        assert_eq!(read(HKEY_CURRENT_USER, &key), None);
        // Resuming what is not paused is fine.
        set(HKEY_CURRENT_USER, &key, false).unwrap();
        // SAFETY: the key is the one made above.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)) }.ok().unwrap();
    }
}
