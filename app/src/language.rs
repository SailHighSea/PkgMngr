//! The language Windows is shown in.

use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

use pkgmngr_core::i18n;

/// The first display language, such as `de-DE`.
fn display_language() -> Option<String> {
    let mut count = 0;
    let mut name = [0u16; 512];
    let mut length = name.len() as u32;
    // SAFETY: the buffer is as long as `length` says, and Windows writes no further.
    let done = unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, name.as_mut_ptr(), &mut length) };
    let end = name.iter().position(|&c| c == 0)?;
    (done != 0 && end > 0).then(|| String::from_utf16_lossy(&name[..end]))
}

/// Picks the text's language; `None` is English. `PKGMNGR_LANG` overrides Windows, to see
/// another language without changing the PC.
pub fn choose() -> Option<&'static str> {
    let locale = std::env::var("PKGMNGR_LANG").ok().or_else(display_language)?;
    let code = i18n::language_for(&locale)?;
    i18n::set_language(code);
    Some(code)
}
