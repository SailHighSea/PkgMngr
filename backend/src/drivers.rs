//! Reading the driver store with `pnputil`, copying drivers into a backup as one `.7z` each
//! with Windows' own `tar`, and checking them again before a restore. Nothing here changes the
//! drivers of this PC.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use pkgmngr_core::{
    drivers::{self, Driver, File, Level, Saved},
    i18n::tr,
    Package,
};

use windows_sys::Win32::Security::Cryptography::{
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
};

use crate::tools::system32;

/// The third-party driver packages of this PC.
pub fn list() -> Result<Vec<Driver>, String> {
    let output = system32("pnputil.exe")?.args(["/enum-drivers", "/devices", "/format", "xml"]).output().map_err(|e| e.to_string())?;
    drivers::parse(&String::from_utf8_lossy(&output.stdout)).ok_or_else(|| tr("Windows could not list the drivers."))
}

fn export(published: &str, target: &Path) -> Result<(), String> {
    let output = system32("pnputil.exe")?.arg("/export-driver").arg(published).arg(target).output().map_err(|e| e.to_string())?;
    output.status.success().then_some(()).ok_or_else(|| tr("Windows could not export the driver."))
}

// `tar.exe` cannot open a path with letters outside the PC's own code page, so it is always run
// inside the folder concerned and given only names we made or the driver's own.

/// What a backup is doing, for those watching.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// This driver is being copied.
    Start(String),
    /// It is done, with the size it takes; `None` when it could not be copied.
    Done(String, Option<u64>),
}

fn stopped() -> String {
    tr("Stopped. Nothing was saved.")
}

/// Packs what is in `folder` into `name` beside it.
fn pack(folder: &Path, name: &str, level: Level, stop: &AtomicBool) -> Result<(), String> {
    let mut command = system32("tar.exe")?;
    command.current_dir(folder).args(["--format", "7zip", "--options", level.options(), "-cf"]).arg(Path::new("..").join(name));
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        command.arg(Path::new(".").join(entry.map_err(|e| e.to_string())?.file_name()));
    }
    let failed = || tr("The driver could not be compressed.");
    // Watched, not waited for: a large driver takes long enough to want to stop it.
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    loop {
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(stopped());
        }
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => return status.success().then_some(()).ok_or_else(failed),
            None => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
}

/// Unpacks `archive` into a new folder under the user's temporary one and hashes what is there.
fn whole(archive: &Path, saved: &[File]) -> bool {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!("pkgmngr-driver-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&folder);
    let inside = folder.join("files");
    let unpacked = fs::create_dir_all(&inside).is_ok()
        && fs::copy(archive, folder.join("pack.7z")).is_ok()
        && system32("tar.exe").ok().and_then(|mut tar| tar.current_dir(&inside).args(["-xf", r"..\pack.7z"]).output().ok()).is_some_and(|o| o.status.success());
    let same = unpacked && saved.iter().all(|f| hash(&inside.join(&f.path)).is_ok_and(|h| h == f.sha256));
    let _ = fs::remove_dir_all(&folder);
    same
}

/// Asks Windows Update itself (2), as a company server may hold no drivers. It only reads.
const SEARCH: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$searcher = (New-Object -ComObject Microsoft.Update.Session).CreateUpdateSearcher()
$searcher.ServerSelection = 2
$found = $searcher.Search("IsInstalled=0 and IsHidden=0").Updates
$offers = @(foreach ($u in $found) {
    # Drivers, and what Windows files under Security Updates.
    $security = [bool](@($u.Categories | Where-Object { $_.CategoryID -eq '0fa1201d-4330-4fa8-8ae9-b877473b6441' }).Count)
    if ($u.Type -ne 2 -and -not $security) { continue }
    @{ id = $u.Identity.UpdateID; title = $u.Title; maker = $u.DriverProvider; model = $u.DriverModel; class = $u.DriverClass
       date = $(if ($u.DriverVerDate) { $u.DriverVerDate.ToString('yyyy-MM-dd') }); size = [long]$u.MaxDownloadSize
       security = $security; kb = "$(@($u.KBArticleIDs)[0])" }
})
ConvertTo-Json -Compress -Depth 3 -InputObject @{ offers = $offers }"#;

/// The driver updates Windows Update offers this PC.
pub fn offers() -> Result<Vec<Package>, String> {
    let failed = || tr("Windows Update could not be searched.");
    let output =
        system32(r"WindowsPowerShell\v1.0\powershell.exe")?.args(["-NoProfile", "-NonInteractive", "-Command", SEARCH]).output().map_err(|_| failed())?;
    output.status.success().then(|| drivers::offers(&String::from_utf8_lossy(&output.stdout))).flatten().ok_or_else(failed)
}

/// Downloads and installs one offered driver update, its progress going to `out`. Needs
/// administrator rights. Stop ends PowerShell; what Windows already took on carries on.
pub fn install(id: &str, stop: &AtomicBool, out: impl FnMut(String)) -> Result<i32, String> {
    let script = drivers::install_script(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let program = crate::admin::windows_dir().ok_or("Windows folder unknown")?.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let args = ["-NoProfile", "-NonInteractive", "-Command", &script].map(String::from);
    crate::runner::stream(&program, &args, stop, out).map_err(|e| e.to_string())
}

/// SHA-256 by Windows' own library. A backup holds hundreds of files, too many to start
/// `certutil` for each.
fn hash(file: &Path) -> Result<String, String> {
    let mut source = fs::File::open(file).map_err(|e| e.to_string())?;
    let mut buffer = vec![0u8; 1 << 16];
    let mut digest = [0u8; 32];
    let mut handle: BCRYPT_HASH_HANDLE = std::ptr::null_mut();
    let failed = || tr("The file could not be checked.");
    // SAFETY: the handle is made here and destroyed below; every buffer is passed with its length.
    unsafe {
        if BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) != 0 {
            return Err(failed());
        }
        let done = loop {
            match source.read(&mut buffer) {
                Ok(0) => break BCryptFinishHash(handle, digest.as_mut_ptr(), digest.len() as u32, 0) == 0,
                Ok(read) if BCryptHashData(handle, buffer.as_ptr(), read as u32, 0) == 0 => {}
                _ => break false,
            }
        };
        BCryptDestroyHash(handle);
        done.then(|| digest.iter().map(|b| format!("{b:02x}")).collect()).ok_or_else(failed)
    }
}

/// Every file under `folder`, by its path inside it, with its hash.
fn files(folder: &Path, inside: &str, found: &mut Vec<File>) -> Result<(), String> {
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = format!("{inside}{}", entry.file_name().to_string_lossy());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            files(&entry.path(), &format!("{path}/"), found)?;
        } else {
            found.push(File { sha256: hash(&entry.path())?, path });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(())
}

pub struct Exported {
    /// The drivers folder, by its name beside the backup file.
    pub folder: String,
    pub saved: Vec<Saved>,
    /// The INF names of those that could not be copied.
    pub failed: Vec<String>,
}

/// Copies `chosen` into a new `drivers-<date>` folder in `beside`. The folder takes that
/// name only when it is complete; an older one is never written over.
pub fn back_up(
    chosen: &[Driver],
    beside: &Path,
    date: &str,
    level: Level,
    export: impl Fn(&str, &Path) -> Result<(), String>,
    stop: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<Exported, String> {
    let folder = (1..1000)
        .map(|n| if n == 1 { format!("drivers-{date}") } else { format!("drivers-{date}-{n}") })
        .find(|name| !beside.join(name).exists() && !beside.join(format!("{name}.partial")).exists())
        .ok_or_else(|| tr("Windows could not export the driver."))?;
    let partial = beside.join(format!("{folder}.partial"));
    fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
    let (mut saved, mut failed) = (Vec::<Saved>::new(), Vec::new());
    for driver in chosen {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let name = driver.published.to_ascii_lowercase();
        let target = partial.join(name.trim_end_matches(".inf"));
        let named = drivers::archive_name(driver);
        let name = (1..1000)
            .map(|n| if n == 1 { format!("{named}.7z") } else { format!("{named} ({n}).7z") })
            .find(|name| !saved.iter().any(|s| s.folder.eq_ignore_ascii_case(name)))
            .unwrap_or_else(|| format!("{named}.7z"));
        let archive = partial.join(&name);
        let title = name.trim_end_matches(".7z").to_string();
        progress(Progress::Start(title.clone()));
        let copied = fs::create_dir_all(&target).map_err(|e| e.to_string()).and_then(|()| export(&driver.published, &target)).and_then(|()| {
            let mut found = Vec::new();
            files(&target, "", &mut found)?;
            let entry = Saved {
                folder: name.clone(),
                inf: driver.inf.clone(),
                maker: driver.maker.clone(),
                class: driver.class.clone(),
                version: driver.version.clone(),
                files: found,
            };
            if !entry.safe() {
                return Err(tr("Windows could not export the driver."));
            }
            pack(&target, &name, level, stop)?;
            Ok(entry)
        });
        // Only the archive is kept.
        let _ = fs::remove_dir_all(&target);
        if stop.load(Ordering::SeqCst) {
            break;
        }
        match copied {
            Ok(entry) => {
                progress(Progress::Done(title, fs::metadata(&archive).ok().map(|m| m.len())));
                saved.push(entry);
            }
            Err(_) => {
                let _ = fs::remove_file(&archive);
                progress(Progress::Done(title, None));
                failed.push(driver.inf.clone());
            }
        }
    }
    if stop.load(Ordering::SeqCst) {
        let _ = fs::remove_dir_all(&partial);
        return Err(stopped());
    }
    if saved.is_empty() {
        let _ = fs::remove_dir_all(&partial);
        return Err(tr("Windows could not export the driver."));
    }
    fs::rename(&partial, beside.join(&folder)).map_err(|e| e.to_string())?;
    Ok(Exported { folder, saved, failed })
}

pub fn back_up_here(chosen: &[Driver], beside: &Path, date: &str, level: Level, stop: &AtomicBool, progress: impl FnMut(Progress)) -> Result<Exported, String> {
    back_up(chosen, beside, date, level, export, stop, progress)
}

/// A driver of an opened backup.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub driver: Saved,
    /// Its `.7z`, or in an older backup its INF, when every file is as it was saved; `None` when not.
    pub inf: Option<PathBuf>,
    /// This PC has it already, as new or newer.
    pub here: bool,
}

/// Checks the drivers a backup lists against the files beside it.
pub fn check(beside: &Path, folder: &str, saved: &[Saved], installed: &[Driver]) -> Vec<Found> {
    saved
        .iter()
        .map(|driver| {
            let inf = (drivers::plain(folder) && driver.safe()).then(|| beside.join(folder).join(&driver.folder)).and_then(|at| {
                if driver.packed() {
                    return whole(&at, &driver.files).then_some(at);
                }
                let same = driver.files.iter().all(|f| hash(&at.join(&f.path)).is_ok_and(|h| h == f.sha256));
                same.then(|| at.join(&driver.inf))
            });
            Found { here: driver.here(installed), driver: driver.clone(), inf }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_hashed_as_sha_256() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\drivers-hash");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("abc"), b"abc").unwrap();
        fs::write(dir.join("empty"), b"").unwrap();
        assert_eq!(hash(&dir.join("abc")).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hash(&dir.join("empty")).unwrap(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert!(hash(&dir.join("gone")).is_err());
    }

    #[test]
    fn a_backup_holds_what_could_be_copied_and_notices_a_changed_file() {
        // A name outside ASCII, as a user's folder may have.
        let beside = Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\test\\drivers-unit \u{e9}\u{4e2d}");
        let _ = fs::remove_dir_all(&beside);
        let driver = |published: &str, inf: &str| Driver {
            published: published.into(),
            inf: inf.into(),
            version: "01/02/2026 1.0".into(),
            used: true,
            ..Driver::default()
        };
        let chosen = [driver("oem1.inf", "a.inf"), driver("oem2.inf", "broken.inf")];
        let export = |published: &str, target: &Path| {
            if published == "oem2.inf" {
                return Err("no".to_string());
            }
            fs::write(target.join("a.inf"), b"[Version]").unwrap();
            fs::write(target.join("a.cat"), b"").unwrap();
            Ok(())
        };
        let first = back_up(&chosen, &beside, "2026-01-02", Level::Normal, export, &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!((first.folder.as_str(), first.saved.len(), first.failed.as_slice()), ("drivers-2026-01-02", 1, &["broken.inf".to_string()][..]));
        assert_eq!(back_up(&chosen, &beside, "2026-01-02", Level::Normal, export, &AtomicBool::new(false), |_| {}).unwrap().folder, "drivers-2026-01-02-2");
        // Nothing copied leaves no folder.
        assert!(back_up(&chosen[1..], &beside, "2026-01-03", Level::Off, export, &AtomicBool::new(false), |_| {}).is_err());
        assert!(!beside.join("drivers-2026-01-03").exists() && !beside.join("drivers-2026-01-03.partial").exists());

        // Stopped part way, it leaves nothing behind.
        let stop = AtomicBool::new(false);
        let stopped = back_up(&chosen, &beside, "2026-01-04", Level::Normal, export, &stop, |_| stop.store(true, Ordering::SeqCst));
        assert!(stopped.is_err() && !beside.join("drivers-2026-01-04").exists() && !beside.join("drivers-2026-01-04.partial").exists());

        let found = check(&beside, &first.folder, &first.saved, &[]);
        assert!(found[0].inf.is_some() && !found[0].here);
        // One readable .7z each, and no loose folder.
        let archive = beside.join(&first.folder).join("a 1.0.7z");
        assert_eq!((first.saved[0].folder.as_str(), fs::read_dir(beside.join(&first.folder)).unwrap().count()), ("a 1.0.7z", 1));
        assert_eq!((found[0].inf.as_deref(), &fs::read(&archive).unwrap()[..2]), (Some(archive.as_path()), &b"7z"[..]));
        fs::write(&archive, b"changed").unwrap();
        assert!(check(&beside, &first.folder, &first.saved, &[])[0].inf.is_none());
        assert!(check(&beside, "..", &first.saved, &[])[0].inf.is_none());
    }

    #[test]
    #[ignore = "asks Windows Update"]
    fn probe_offers() {
        let started = std::time::Instant::now();
        println!("{:?} in {:?}", offers(), started.elapsed());
    }

    #[test]
    #[ignore = "exports this PC's drivers into test\\drivers-probe"]
    fn probe_drivers() {
        let beside = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\drivers-probe");
        let all = list().unwrap();
        let chosen: Vec<Driver> = all.iter().filter(|d| d.suggested()).cloned().collect();
        let level = match std::env::var("LEVEL").as_deref() {
            Ok("off") => Level::Off,
            Ok("smallest") => Level::Smallest,
            _ => Level::Normal,
        };
        let started = std::time::Instant::now();
        let done = back_up_here(&chosen, &beside, "probe", level, &AtomicBool::new(false), |_| {}).unwrap();
        println!(
            "{} packages, {} chosen, {} saved, {} failed {:?}, {:?}",
            all.len(),
            chosen.len(),
            done.saved.len(),
            done.failed.len(),
            done.failed,
            started.elapsed()
        );
        let started = std::time::Instant::now();
        let found = check(&beside, &done.folder, &done.saved, &all);
        println!(
            "checked: {} whole, {} here, {:?}",
            found.iter().filter(|f| f.inf.is_some()).count(),
            found.iter().filter(|f| f.here).count(),
            started.elapsed()
        );
    }
}
