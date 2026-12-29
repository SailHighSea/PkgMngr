//! Collections and backups on disk, and the Windows file dialogs that pick them.

use pkgmngr_core::i18n::trf;
use std::{
    fs,
    path::{Path, PathBuf},
};

use pkgmngr_core::backup::{App, Step};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::HWND,
        System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub name: String,
    pub items: Vec<Step>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// Tells a backup from any other .json file.
    pub kind: String,
    pub created: String,
    /// What was saved on its own: "mine", "windows" or "drivers"; empty for everything.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part: String,
    pub apps: Vec<App>,
    /// The folder beside this file that holds the drivers; empty when none were saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub drivers_folder: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<pkgmngr_core::drivers::Saved>,
}

pub const KIND: &str = "pkgmngr-backup";
/// Far more than any list of apps needs.
const LIMIT: u64 = 8 * 1024 * 1024;

/// `None` when the file is missing, too large or not of this shape.
pub fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    if fs::metadata(file).ok()?.len() > LIMIT {
        return None;
    }
    let bytes = fs::read(file).ok()?;
    // Some editors put a byte order mark in front.
    serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).ok()
}

pub fn write<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let save = || -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = file.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec_pretty(value)?)?;
        fs::rename(temp, file)
    };
    save().map_err(|e| trf("{} not saved: {}", &[&file.display(), &e]))
}

pub fn read_backup(file: &Path) -> Option<Backup> {
    read::<Backup>(file).filter(|b| b.kind == KIND)
}

/// The file a backup is saved as. One of a part never replaces the whole one of that day.
pub fn backup_name(created: &str, part: &str) -> String {
    match part {
        "" => format!("backup-{created}.json"),
        part => format!("backup-{created}-{part}.json"),
    }
}

/// Whether `name` is a bare `backup-<date>.json`, with no folder in it.
pub fn is_backup_name(name: &str) -> bool {
    name.starts_with("backup-") && name.ends_with(".json") && !name.contains(['/', '\\', ':'])
}

/// Where `name` is, if it is a backup in `dir`. Anything else must not be deleted.
pub fn backup_in(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let file = dir.join(name);
    if !is_backup_name(name) || read_backup(&file).is_none() {
        return Err("not a backup".into());
    }
    Ok(file)
}

/// Every backup in the folder with its file name, newest first. Unreadable ones are left out.
pub fn backups(dir: &Path) -> Vec<(String, Backup)> {
    let mut found: Vec<(String, Backup)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| is_backup_name(name))
        .filter_map(|name| read_backup(&dir.join(&name)).map(|backup| (name, backup)))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found
}

/// Shows the Open or Save dialog; `None` when it is cancelled. Blocks until closed.
pub fn pick(owner: isize, save: Option<&str>) -> Option<PathBuf> {
    // A dialog needs a thread of its own with this kind of COM.
    let name = save.map(str::to_owned);
    std::thread::spawn(move || {
        // SAFETY: COM is initialised on this thread and released after the dialog objects
        // are dropped; all strings are NUL-terminated and outlive the calls.
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let picked = show(HWND(owner as *mut _), name.as_deref());
            if started {
                CoUninitialize();
            }
            picked
        }
    })
    .join()
    .ok()
    .flatten()
}

/// Shows the dialog for choosing a folder; `None` when it is cancelled. Blocks until closed.
pub fn pick_folder(owner: isize) -> Option<PathBuf> {
    std::thread::spawn(move || {
        // SAFETY: as in `pick`; the returned string is freed once copied.
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let picked = (|| {
                let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
                dialog.SetOptions(dialog.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?;
                dialog.Show(Some(HWND(owner as *mut _))).ok()?;
                let raw = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let path = raw.to_string().ok().map(PathBuf::from);
                CoTaskMemFree(Some(raw.0 as *const _));
                path
            })();
            if started {
                CoUninitialize();
            }
            picked
        }
    })
    .join()
    .ok()
    .flatten()
}

/// # Safety
/// COM must be initialised on this thread, and `owner` must be a window of this app.
unsafe fn show(owner: HWND, save: Option<&str>) -> Option<PathBuf> {
    let dialog: IFileDialog = match save {
        Some(_) => {
            let save: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            save.into()
        }
        None => {
            let open: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            open.into()
        }
    };
    let filter = [COMDLG_FILTERSPEC { pszName: w!("PkgMngr file (*.json)"), pszSpec: w!("*.json") }];
    dialog.SetFileTypes(&filter).ok()?;
    dialog.SetDefaultExtension(w!("json")).ok()?;
    if let Some(name) = save {
        dialog.SetFileName(&HSTRING::from(name)).ok()?;
    }
    dialog.Show(Some(owner)).ok()?;
    let raw = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = raw.to_string().ok().map(PathBuf::from);
    CoTaskMemFree(Some(raw.0 as *const _));
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_files_load_again_and_others_are_refused() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\collections");
        let _ = fs::remove_dir_all(&dir);
        let app = App { id: "A.B".into(), source: "winget".into(), name: "B".into() };
        let backup = Backup {
            kind: KIND.into(),
            created: "2000-01-02".into(),
            part: String::new(),
            apps: vec![app.clone()],
            drivers_folder: String::new(),
            drivers: Vec::new(),
        };
        let file = dir.join("backup-2000-01-02.json");
        write(&file, &backup).unwrap();
        write(&dir.join("backup-1999-01-01.json"), &backup).unwrap();
        fs::write(dir.join("backup-2001-01-01.json"), b"{broken").unwrap();
        let names: Vec<String> = backups(&dir).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["backup-2000-01-02.json", "backup-1999-01-01.json"]);
        assert!(backup_in(&dir, "backup-1999-01-01.json").is_ok());
        for other in ["backup-2001-01-01.json", "backup-1998-01-01.json", r"..\backup-x.json"] {
            assert!(backup_in(&dir, other).is_err(), "{other}");
        }
        assert!(!is_backup_name(r"..\backup-x.json") && !is_backup_name("C:backup-x.json"));
        assert_eq!(read_backup(&file), Some(backup));
        assert_eq!(backup_name("2000-01-02", ""), "backup-2000-01-02.json");
        assert_eq!(backup_name("2000-01-02", "mine"), "backup-2000-01-02-mine.json");
        assert!(is_backup_name(&backup_name("2000-01-02", "drivers")));

        let lists = vec![Collection { name: "New PC".into(), items: vec![Step { action: "install".into(), app }] }];
        let file = dir.join("collections.json");
        write(&file, &lists).unwrap();
        assert_eq!(read::<Vec<Collection>>(&file), Some(lists));
        assert_eq!(read_backup(&file), None);
        fs::write(&file, b"{broken").unwrap();
        assert_eq!(read::<Vec<Collection>>(&file), None);
    }
}
