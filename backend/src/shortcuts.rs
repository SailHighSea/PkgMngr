//! Start menu and desktop shortcuts for apps installed from GitHub.

use pkgmngr_core::i18n::{tr, trf};
use std::path::{Path, PathBuf};

use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
        UI::Shell::{FOLDERID_Desktop, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT},
    },
};

/// Where this user's Start menu lists apps.
pub fn start_menu() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Start Menu\Programs"))
}

/// The desktop, which OneDrive may have moved.
pub fn desktop() -> Option<PathBuf> {
    // SAFETY: the returned string is read once and then freed.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path
    }
}

/// Makes `link` open `target`. A file already there is never written over.
pub fn create(link: &Path, target: &Path) -> Result<(), String> {
    if link.exists() {
        return Err(trf("{} already exists, so it was left as it is.", &[&link.display()]));
    }
    let (file, program) = (link.to_path_buf(), target.to_path_buf());
    // COM of this kind needs a thread of its own.
    std::thread::spawn(move || {
        // SAFETY: COM is initialised on this thread and released after the objects are
        // dropped; the strings outlive the calls.
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let saved = (|| -> windows::core::Result<()> {
                let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                shortcut.SetPath(&HSTRING::from(program.as_path()))?;
                if let Some(folder) = program.parent() {
                    shortcut.SetWorkingDirectory(&HSTRING::from(folder))?;
                }
                shortcut.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_path()), true)
            })();
            if started {
                CoUninitialize();
            }
            saved.map_err(|e| trf("Shortcut not made: {}", &[&e]))
        }
    })
    .join()
    .map_err(|_| tr("Shortcut not made.").to_string())?
}
