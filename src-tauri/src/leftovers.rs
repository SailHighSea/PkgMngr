//! Finds what an uninstall left behind and removes what the user ticked. Folders go to
//! the Recycle Bin; registry keys are saved to a .reg file before they are deleted.
//! Only entries from the last scan can be removed: the UI sends their positions, never paths.

use std::{
    fs,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use pkgmngr_core::leftovers::{app_keys, can_prune, is_maker, is_program_file, key, may_be_left, program_of, prune, publisher_key, shared, still_installed, Installed};
use serde::{Deserialize, Serialize};
use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    Win32::{
        System::Registry::{
            RegCloseKey, RegDeleteKeyW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SAM_FLAGS,
        },
        UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW},
    },
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL: [(HKEY, &str); 3] = [
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
];

#[derive(Deserialize, Clone)]
pub struct App {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Leftover {
    /// The app it belonged to.
    pub app: String,
    /// "folder" or "registry".
    pub kind: &'static str,
    pub path: String,
    pub size: Option<u64>,
    /// Ticked from the start. Data folders are not.
    pub sure: bool,
    pub note: &'static str,
    pub admin: bool,
}

#[derive(Serialize, Default)]
pub struct Found {
    pub items: Vec<Leftover>,
    /// Programs that were not searched, and why.
    pub skipped: Vec<String>,
}

/// Where to look.
pub struct Places {
    /// Folders holding programs.
    pub programs: Vec<PathBuf>,
    /// Folders holding settings and documents.
    pub data: Vec<PathBuf>,
    pub registry: Vec<(HKEY, &'static str, &'static str)>,
}

impl Places {
    pub fn of_this_computer() -> Self {
        let dir = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let local = dir("LOCALAPPDATA");
        Self {
            programs: [dir("ProgramW6432"), dir("ProgramFiles(x86)"), local.as_ref().map(|l| l.join("Programs"))]
                .into_iter()
                .flatten()
                .collect(),
            data: [dir("APPDATA"), local, dir("ProgramData")].into_iter().flatten().collect(),
            registry: vec![
                (HKEY_CURRENT_USER, "HKCU", "Software"),
                (HKEY_LOCAL_MACHINE, "HKLM", "SOFTWARE"),
                (HKEY_LOCAL_MACHINE, "HKLM", r"SOFTWARE\WOW6432Node"),
            ],
        }
    }
}

fn subkeys(hive: HKEY, path: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut root = HKEY::default();
    // SAFETY: the path is NUL-terminated, the buffer is as long as stated, and the key
    // is closed once.
    unsafe {
        if RegOpenKeyExW(hive, &HSTRING::from(path), None, KEY_READ, &mut root).is_err() {
            return names;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut length = name.len() as u32;
            if RegEnumKeyExW(root, i, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None).is_err() {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..length as usize]));
        }
        let _ = RegCloseKey(root);
    }
    names
}

/// The hive and the path inside it of a key written as `HKCU\...` or `HKLM\...`.
fn hive_of(path: &str) -> Option<(HKEY, &str)> {
    let (hive, rest) = path.split_once('\\')?;
    match hive {
        "HKCU" => Some((HKEY_CURRENT_USER, rest)),
        "HKLM" => Some((HKEY_LOCAL_MACHINE, rest)),
        _ => None,
    }
}

fn key_names(path: &str) -> Vec<String> {
    hive_of(path).map(|(hive, rest)| subkeys(hive, rest)).unwrap_or_default()
}

fn may_delete(path: &str) -> bool {
    const DELETE: REG_SAM_FLAGS = REG_SAM_FLAGS(0x0001_0000);
    let Some((hive, rest)) = hive_of(path) else { return false };
    let mut key = HKEY::default();
    // SAFETY: the path is NUL-terminated and an opened key is closed once.
    unsafe {
        let ok = RegOpenKeyExW(hive, &HSTRING::from(rest), None, DELETE, &mut key).is_ok();
        if ok {
            let _ = RegCloseKey(key);
        }
        ok
    }
}

fn delete_empty(path: &str) -> bool {
    // SAFETY: the path is NUL-terminated. Only a key without subkeys can be deleted.
    hive_of(path).is_some_and(|(hive, rest)| unsafe { RegDeleteKeyW(hive, &HSTRING::from(rest)) }.is_ok())
}

/// Where Windows notes the programs that have run.
const RAN: [&str; 2] = [
    r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache",
    r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store",
];

fn value_names(hive: HKEY, path: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut root = HKEY::default();
    // SAFETY: the path is NUL-terminated, the buffer is as long as stated, and the key
    // is closed once.
    unsafe {
        if RegOpenKeyExW(hive, &HSTRING::from(path), None, KEY_READ, &mut root).is_err() {
            return names;
        }
        let mut name = vec![0u16; 16_384]; // the longest a value name can be
        for i in 0.. {
            let mut length = name.len() as u32;
            if RegEnumValueW(root, i, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None).is_err() {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..length as usize]));
        }
        let _ = RegCloseKey(root);
    }
    names
}

/// Paths of the programs that have run on this computer.
pub fn ran_before() -> Vec<String> {
    RAN.iter()
        .flat_map(|path| value_names(HKEY_CURRENT_USER, path))
        .map(|name| name.trim_end_matches(".FriendlyAppName").trim_end_matches(".ApplicationCompany").to_string())
        .collect()
}

/// Programs that ran from a program folder and are not there any more. An update leaves
/// other program files in the folder, so only a folder with none counts.
pub fn removed(ran: &[String], places: &Places) -> Vec<App> {
    let mut found: Vec<App> = Vec::new();
    for path in ran {
        if !path.to_lowercase().ends_with(".exe") || Path::new(path).exists() {
            continue;
        }
        for root in &places.programs {
            let prefix = format!(r"{}\", root.display());
            if !path.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(&prefix)) {
                continue;
            }
            let parts: Vec<&str> = path[prefix.len()..].split('\\').collect();
            let Some((name, id, depth)) = program_of(&parts) else { continue };
            let folder = parts[..depth].iter().fold(root.clone(), |folder, part| folder.join(part));
            if (folder.exists() && holds_programs(&folder)) || found.iter().any(|a| a.name.eq_ignore_ascii_case(&name)) {
                continue;
            }
            found.push(App { id, name });
        }
    }
    found
}

/// Everything in Windows' uninstall list.
pub fn installed() -> Vec<Installed> {
    let mut found = Vec::new();
    for (hive, path) in UNINSTALL {
        for entry in subkeys(hive, path) {
            let full = format!(r"{path}\{entry}");
            // SAFETY: the key name and value names are NUL-terminated by `value`.
            let read = |name| unsafe { crate::icons::value(hive, &full, name) }.unwrap_or_default();
            let name = read("DisplayName");
            if !name.is_empty() {
                found.push(Installed { name, publisher: read("Publisher"), location: read("InstallLocation") });
            }
        }
    }
    found
}

/// Where the programs say they are, read before they are uninstalled.
pub fn locations(apps: &[App], installed: &[Installed]) -> Vec<PathBuf> {
    let keys: Vec<String> = apps.iter().flat_map(|a| app_keys(&a.name, &a.id)).collect();
    installed
        .iter()
        .filter(|p| keys.contains(&key(&p.name)))
        .map(|p| PathBuf::from(p.location.trim().trim_matches('"').trim_end_matches('\\')))
        // Only a folder named after the program: some record a drive or a shared folder.
        .filter(|p| p.is_absolute() && p.components().count() > 2)
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| keys.contains(&key(n))))
        .collect()
}

/// A real folder: a link or junction could lead anywhere.
fn plain_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// Total size, or `None` when there are too many files to count quickly.
fn size(folder: &Path) -> Option<u64> {
    let (mut total, mut seen, mut pending) = (0, 0, vec![folder.to_path_buf()]);
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 20_000 {
                return None;
            }
            // Neither call follows links.
            match entry.metadata() {
                Ok(m) if m.is_dir() => pending.push(entry.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    Some(total)
}

/// Names under `parent` that are the program's, directly or inside its maker's folder.
fn matching(names: impl Fn(&str) -> Vec<String>, app: &App) -> Vec<(String, String)> {
    let keys = app_keys(&app.name, &app.id);
    let maker = publisher_key(&app.id);
    let mut found = Vec::new();
    for name in names("") {
        if keys.contains(&key(&name)) {
            found.push((name.clone(), name));
        } else if maker.as_ref() == Some(&key(&name)) {
            for inner in names(&name) {
                if keys.contains(&key(&inner)) {
                    found.push((format!(r"{name}\{inner}"), inner));
                }
            }
        }
    }
    found
}

fn folders(parent: &Path) -> Vec<String> {
    fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| plain_folder(&e.path()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

pub fn scan(apps: &[App], known: &[PathBuf], places: &Places, installed: &[Installed], elevated: bool) -> Found {
    let mut found = Found::default();
    for app in apps {
        let keys = app_keys(&app.name, &app.id);
        if still_installed(&keys, installed) {
            found.skipped.push(format!("{}: a copy is still installed, so nothing of it is offered.", app.name));
            continue;
        }
        let mut add = |kind, path: String, name: &str, sure, note, admin| {
            if shared(&path, name, installed) || found.items.iter().any(|l| l.path.eq_ignore_ascii_case(&path)) {
                return;
            }
            let size = (kind == "folder").then(|| size(Path::new(&path))).flatten();
            found.items.push(Leftover { app: app.name.clone(), kind, path, size, sure, note, admin: admin && !elevated });
        };
        let system = |path: &str| path.to_lowercase().contains(r"\program files");

        for folder in known {
            let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if keys.contains(&key(name)) && plain_folder(folder) {
                let path = folder.display().to_string();
                let admin = system(&path);
                add("folder", path, name, true, "", admin);
            }
        }
        for (roots, sure, note) in [(&places.programs, true, ""), (&places.data, false, "your settings and data")] {
            for root in roots {
                for (relative, name) in matching(|inner| folders(&root.join(inner)), app) {
                    let path = root.join(relative).display().to_string();
                    // %LOCALAPPDATA%\Programs holds programs, not data.
                    if !sure && places.programs.iter().any(|p| p.as_os_str().eq_ignore_ascii_case(&path)) {
                        continue;
                    }
                    let admin = system(&path);
                    add("folder", path, &name, sure, note, admin);
                }
            }
        }
        for (hive, short, base) in &places.registry {
            let names = |inner: &str| match inner {
                "" => subkeys(*hive, base),
                inner => subkeys(*hive, &format!(r"{base}\{inner}")),
            };
            for (relative, name) in matching(names, app) {
                add("registry", format!(r"{short}\{base}\{relative}"), &name, true, "", *short == "HKLM");
            }
        }
    }
    found
}

/// Whether a program file is somewhere inside. A folder that cannot be read, or is too
/// big to look through, counts as having one.
fn holds_programs(folder: &Path) -> bool {
    let (mut seen, mut pending) = (0, vec![folder.to_path_buf()]);
    while let Some(folder) = pending.pop() {
        let Ok(entries) = fs::read_dir(folder) else { return true };
        for entry in entries {
            seen += 1;
            let Ok((entry, kind)) = entry.and_then(|e| e.file_type().map(|kind| (e, kind))) else { return true };
            // A link leads elsewhere, so what it holds is unknown.
            if seen > 5_000 || kind.is_symlink() || is_program_file(&entry.file_name().to_string_lossy()) {
                return true;
            }
            if kind.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    false
}

/// Folders under Program Files with no program left in them, and in no installed app's use.
fn bare_folders(places: &Places, installed: &[Installed], elevated: bool) -> Vec<Leftover> {
    let mut found = Vec::new();
    for root in &places.programs {
        for top in folders(root) {
            // A maker's folder is never offered whole, only the programs' folders in it.
            let names = if is_maker(&top) {
                folders(&root.join(&top)).into_iter().map(|inner| (root.join(&top).join(&inner), inner)).collect()
            } else {
                vec![(root.join(&top), top)]
            };
            for (folder, name) in names {
                let path = folder.display().to_string();
                // %LOCALAPPDATA%\Programs may itself be one of the roots.
                if !may_be_left(&name) || shared(&path, &name, installed) || holds_programs(&folder) {
                    continue;
                }
                let admin = path.to_lowercase().contains(r"\program files") && !elevated;
                found.push(Leftover { app: name, kind: "folder", size: size(&folder), path, sure: false, note: "no programs inside", admin });
            }
        }
    }
    found
}

/// Everything removed apps seem to have left: what is under the names of the apps that are
/// gone, and program folders that hold no program.
pub fn cleanup(gone: &[App], places: &Places, installed: &[Installed], elevated: bool) -> Vec<Leftover> {
    let mut items = scan(gone, &[], places, installed, elevated).items;
    for bare in bare_folders(places, installed, elevated) {
        if !items.iter().any(|l| l.path.eq_ignore_ascii_case(&bare.path)) {
            items.push(bare);
        }
    }
    // Do not offer a key again once only Windows' own entries are left in it. Without
    // admin every machine key refuses, so only then can it not be told.
    items.retain(|l| l.kind != "registry" || !(elevated || l.path.starts_with("HKCU")) || can_prune(&l.path, &key_names, &may_delete));
    items.sort_by_key(|l| l.app.to_lowercase()); // stable: an app's entries keep their order
    items
}

fn recycle(folder: &Path) -> Result<(), String> {
    if !plain_folder(folder) {
        return Err("it is no longer a plain folder".into());
    }
    trash(folder)
}

/// Sends a file or folder to the Recycle Bin.
pub fn trash(path: &Path) -> Result<(), String> {
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        // Too large for the Recycle Bin: Windows asks before deleting for good.
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_WANTNUKEWARNING.0) as u16,
        ..Default::default()
    };
    // SAFETY: the list is ended by two NULs and outlives the call.
    let code = unsafe { SHFileOperationW(&mut operation) };
    match code {
        0 if !operation.fAnyOperationsAborted.as_bool() && !path.exists() => Ok(()),
        0 => Err("not removed".into()),
        _ => Err(format!("not removed (code {code:#x}); a file may be in use")),
    }
}

fn reg(args: &[&str]) -> Result<(), String> {
    let windows = std::env::var_os("SystemRoot").ok_or("Windows folder unknown")?;
    let output = Command::new(PathBuf::from(windows).join(r"System32\reg.exe"))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

fn delete_key(path: &str, backups: &Path) -> Result<(), String> {
    fs::create_dir_all(backups).map_err(|e| format!("no backup folder: {e}"))?;
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or_default();
    let name: String = path.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let file = backups.join(format!("{time}-{name}.reg"));
    let file = file.to_str().ok_or("unusable backup path")?;
    reg(&["export", path, file, "/y"]).map_err(|e| format!("not saved, so not deleted: {e}"))?;
    let Err(error) = reg(&["delete", path, "/f"]) else { return Ok(()) };
    // Windows protects some entries even from admin: take everything else.
    match prune(path, &key_names, &mut delete_empty).as_slice() {
        [] => Ok(()),
        [first, ..] if first != path => Err(format!("The rest is removed. Windows keeps {first}: only Windows itself may delete it.")),
        _ => Err(error),
    }
}

pub fn remove(item: &Leftover, backups: &Path) -> Result<(), String> {
    match item.kind {
        "folder" => recycle(Path::new(&item.path)),
        _ => delete_key(&item.path, backups),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(name: &str) -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\leftovers").join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn app(name: &str, id: &str) -> App {
        App { id: id.into(), name: name.into() }
    }

    #[test]
    fn finds_the_programs_own_folders_and_leaves_others() {
        let root = sandbox("scan");
        for folder in [r"programs\Sample Editor", r"programs\Sample Editor Pro", r"data\Acme\SampleEditor", r"data\Acme\Other"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join(r"programs\Sample Editor\a.bin"), [0; 10]).unwrap();
        let places = Places { programs: vec![root.join("programs")], data: vec![root.join("data")], registry: Vec::new() };
        let apps = [app("Sample Editor 2.0", "Acme.SampleEditor")];

        let found = scan(&apps, &[], &places, &[], false);
        let got: Vec<(bool, bool)> = found.items.iter().map(|l| (l.sure, l.path.ends_with("SampleEditor"))).collect();
        assert_eq!(got, [(true, false), (false, true)]); // program folder ticked, data not
        assert_eq!(found.items[0].size, Some(10));

        let other = [Installed { name: "Sample Editor 1.0".into(), ..Default::default() }];
        let found = scan(&apps, &[], &places, &other, false);
        assert!(found.items.is_empty() && found.skipped.len() == 1);
    }

    #[test]
    fn cleanup_finds_folders_with_no_programs_and_apps_that_are_gone() {
        let root = sandbox("cleanup");
        for folder in [r"programs\Old Tool\logs", r"programs\Live Tool", r"programs\Common Files", r"programs\Google\Chrome", r"programs\Google\Drive", r"data\Gone App"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join(r"programs\Old Tool\logs\a.log"), "x").unwrap();
        fs::write(root.join(r"programs\Live Tool\a.exe"), "x").unwrap();
        fs::write(root.join(r"programs\Google\Drive\a.dll"), "x").unwrap();
        let places = Places { programs: vec![root.join("programs")], data: vec![root.join("data")], registry: Vec::new() };

        let found = cleanup(&[app("Gone App", "Acme.GoneApp")], &places, &[], false);
        let apps: Vec<&str> = found.iter().map(|l| l.app.as_str()).collect();
        assert_eq!(apps, ["Chrome", "Gone App", "Old Tool"]);

        // Something installed there is left alone.
        let installed = [Installed { name: "Old Tool".into(), ..Default::default() }];
        assert!(cleanup(&[], &places, &installed, false).iter().all(|l| l.app == "Chrome"));
    }

    /// Reads this computer and prints what Cleanup would offer. Removes nothing:
    /// `cargo test -p pkgmngr -- --ignored shows_what --nocapture`.
    #[test]
    #[ignore]
    fn shows_what_cleanup_would_offer_here() {
        for l in cleanup(&[], &Places::of_this_computer(), &installed(), false) {
            println!("{} | {} | {:?} | {}", l.app, l.path, l.size, l.note);
        }
    }

    #[test]
    fn a_program_that_ran_and_is_gone_is_found_but_an_updated_one_is_not() {
        let root = sandbox("ran");
        fs::create_dir_all(root.join(r"programs\Live Tool\2.0")).unwrap();
        fs::write(root.join(r"programs\Live Tool\2.0\a.exe"), "x").unwrap();
        fs::create_dir_all(root.join(r"data\Google\Chrome")).unwrap();
        let places = Places { programs: vec![root.join("programs")], data: vec![root.join("data")], registry: Vec::new() };
        let at = |rest: &str| root.join("programs").join(rest).display().to_string();
        let ran = [at(r"Google\Chrome\Application\chrome.exe"), at(r"Live Tool\1.0\a.exe"), at(r"Live Tool\2.0\a.exe"), r"C:\Elsewhere\b.exe".into()];

        let gone = removed(&ran, &places);
        assert_eq!(gone.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Google Chrome"]);
        let found = cleanup(&gone, &places, &[], false);
        assert!(found.len() == 1 && found[0].path.ends_with(r"Google\Chrome") && !found[0].sure);
    }

    /// Reads this computer and prints what was removed. Changes nothing.
    #[test]
    #[ignore]
    fn shows_the_programs_removed_here() {
        let places = Places::of_this_computer();
        for l in cleanup(&removed(&ran_before(), &places), &places, &installed(), false) {
            println!("{} | {} | {}", l.app, l.path, l.note);
        }
    }

    #[test]
    fn only_an_install_folder_named_after_the_program_counts() {
        let installed = |location: &str| Installed { name: "Sample".into(), publisher: String::new(), location: location.into() };
        let list = [installed(r"C:\"), installed(r"D:\Tools"), installed(r"D:\Tools\Sample\"), installed("")];
        assert_eq!(locations(&[app("Sample", "A.Sample")], &list), [PathBuf::from(r"D:\Tools\Sample")]);
    }

    /// Writes to the Recycle Bin and to the app's own registry key, so it is run by hand:
    /// `cargo test -p pkgmngr -- --ignored removes`.
    #[test]
    #[ignore]
    fn removes_a_folder_and_a_key_it_made_itself() {
        let root = sandbox("remove");
        let folder = root.join("Sample Editor");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.txt"), "x").unwrap();
        recycle(&folder).unwrap();
        assert!(!folder.exists());
        let file = root.join("backup-2000-01-01.json");
        fs::write(&file, "{}").unwrap();
        trash(&file).unwrap(); // how a backup is deleted
        assert!(!file.exists());

        let path = r"HKCU\Software\PkgMngr\SelfTest";
        reg(&["add", path, "/v", "a", "/d", "b", "/f"]).unwrap();
        delete_key(path, &root.join("backups")).unwrap();
        assert!(reg(&["query", path]).is_err());

        // The bottom-up delete used when Windows refuses part of a key.
        reg(&["add", r"HKCU\Software\PkgMngr\SelfTest\a\b", "/f"]).unwrap();
        assert!(may_delete(path) && can_prune(path, &key_names, &may_delete));
        assert!(prune(path, &key_names, &mut delete_empty).is_empty());
        assert!(reg(&["query", path]).is_err());
        assert_eq!(fs::read_dir(root.join("backups")).unwrap().count(), 1);
    }
}
