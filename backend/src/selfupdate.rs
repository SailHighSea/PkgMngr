//! Updating PkgMngr itself, wherever it is run from. Windows lets a running exe be renamed,
//! so the new one is put under the old name and used from the next start.

use pkgmngr_core::i18n::{tr, trf};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Mutex},
    thread,
    time::Duration,
};

use pkgmngr_core::{
    github::{all, Asset, Release},
    selfupdate::{asset, highest, is_self, newer, REPO},
    Action, Package,
};
use serde::Serialize;

use crate::github;

#[derive(Debug, Clone, PartialEq)]
enum State {
    Unchecked,
    Current,
    Available(String),
    /// Replaced on disk; this process is still the old one.
    Updated(String),
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::Unchecked);

fn state() -> State {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Once replaced, only a restart changes anything.
fn set(state: State) {
    let mut held = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if !matches!(*held, State::Updated(_)) {
        *held = state;
    }
}

pub fn version() -> String {
    // Releases and test builds are told their version when built.
    if let Some(version) = option_env!("PKGMNGR_VERSION") {
        return version.into();
    }
    env!("CARGO_PKG_VERSION").into()
}

/// A test build follows the pre-releases too, as does a copy switched to them.
fn follows_pre(data: &Path) -> bool {
    version().contains('-') || github::prereleases(data).iter().any(|id| is_self(id))
}

/// A test build updated to a finished release has no "-" left in its version, so what it
/// was following is noted down first.
fn keep_following(data: &Path, running: &str) -> Result<(), String> {
    if running.contains('-') && !github::prereleases(data).iter().any(|id| is_self(id)) {
        github::set_prerelease(data, REPO, true)?;
    }
    Ok(())
}

fn latest(data: &Path) -> Result<Option<Release>, String> {
    if !follows_pre(data) {
        return github::fetch(REPO, github::wants_pre(&github::prereleases(data), REPO));
    }
    Ok(github::ask(REPO, "?per_page=30")?.and_then(|body| highest(all(REPO, &body))))
}

fn row(tag: String) -> Package {
    Package { available: Some(tag), ..installed() }
}

/// PkgMngr is on the Installed list without being tracked: it is what is running.
pub fn installed() -> Package {
    Package { name: "PkgMngr".into(), id: REPO.into(), version: version(), available: None, source: "github".into(), about: String::new() }
}

/// A cached Installed list may be from another copy, or from before an update.
pub fn put_first(packages: &mut Vec<Package>) {
    packages.retain(|p| !is_self(&p.id));
    packages.insert(0, installed());
}

/// Asks GitHub; the row for the Updates list when there is a newer release. A failure is
/// kept for the About page, so that it does not spoil the other sources' list.
pub fn check(data: &Path) -> Option<Package> {
    if matches!(state(), State::Updated(_)) {
        return None;
    }
    // Nothing newer on the public page: the API is not needed.
    let current = version();
    let found = match github::public_tags(REPO, follows_pre(data)) {
        Some(tags) if !tags.iter().any(|tag| newer(&current, tag)) => Ok(None),
        _ => latest(data),
    };
    set(match found {
        Ok(Some(release)) if newer(&version(), &release.tag) => {
            if let Some(asset) = asset(&release) {
                github::note_size(REPO, &release.tag, asset.size);
            }
            State::Available(release.tag)
        }
        Ok(_) => State::Current,
        Err(error) => State::Failed(error),
    });
    match state() {
        State::Available(tag) => Some(row(tag)),
        _ => None,
    }
}

/// A cached Updates list may be from before this copy was updated.
pub fn still_wanted(package: &Package) -> bool {
    !is_self(&package.id) || !matches!(state(), State::Updated(_)) && package.available.as_deref().is_some_and(|tag| newer(&version(), tag))
}

#[derive(Serialize)]
pub struct Status {
    /// "unchecked", "current", "available", "updated" or "failed".
    pub state: &'static str,
    /// The newer version, or why the check failed.
    pub detail: String,
    /// The running exe.
    pub path: String,
}

/// What the last check found. It asks nothing itself.
pub fn status() -> Status {
    let (state, detail) = match state() {
        State::Unchecked => ("unchecked", String::new()),
        State::Current => ("current", String::new()),
        State::Available(tag) => ("available", tag),
        State::Updated(tag) => ("updated", tag),
        State::Failed(why) => ("failed", why),
    };
    let path = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    Status { state, detail, path }
}

/// Where the replaced exe waits until the new one has started.
fn aside(exe: &Path) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(".pkgmngr-old");
    PathBuf::from(name)
}

/// Puts `new` under the name of `exe`; the old file is moved aside, and back if that fails.
fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = aside(exe);
    let _ = fs::remove_file(&old);
    fs::rename(exe, &old).map_err(|e| trf("The old exe could not be moved: {}", &[&e]))?;
    fs::rename(new, exe).map_err(|e| {
        let _ = fs::rename(&old, exe);
        trf("The new exe could not be put in place: {}", &[&e])
    })
}

/// Removes what an update left, once the new exe runs. The old process may take a moment to
/// let go of its file.
pub fn clean_up() {
    let Ok(exe) = std::env::current_exe() else { return };
    let old = aside(&exe);
    if old.exists() {
        thread::spawn(move || {
            for _ in 0..20 {
                if fs::remove_file(&old).is_ok() {
                    break;
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
    }
}

/// The exe of a release's zip, which holds `PkgMngr\PkgMngr.exe`, unpacked into `work`.
fn unpack(zip: &Path, work: &Path) -> Result<PathBuf, String> {
    let status = crate::tools::system32("tar.exe")?.arg("-xf").arg(zip).arg("-C").arg(work).status().map_err(|e| e.to_string())?;
    let exe = work.join(r"PkgMngr\PkgMngr.exe");
    if !status.success() || !exe.is_file() {
        return Err(tr("The download does not hold PkgMngr."));
    }
    Ok(exe)
}

/// PkgMngr only replaces itself with a file GitHub gave a checksum for; the size alone says
/// too little about a program that is about to run.
fn require_checksum(asset: &Asset) -> Result<(), String> {
    asset
        .sha256
        .as_ref()
        .map(|_| ())
        .ok_or_else(|| tr("GitHub gave no checksum for this release, so PkgMngr was not updated. Try again later, or download it from the Releases page."))
}

/// Downloads the newest release, checks it and puts it where the running exe is.
pub fn run(data: &Path, action: Action, stop: &AtomicBool, mut out: impl FnMut(String)) -> Result<String, String> {
    if action == Action::Uninstall {
        return Err(tr("PkgMngr cannot remove itself. Close it, then delete the exe and PkgMngrData."));
    }
    if let State::Updated(tag) = state() {
        return Ok(trf("{} is already in place. Restart PkgMngr to use it.", &[&tag]));
    }
    let release = latest(data)?.filter(|r| newer(&version(), &r.tag)).ok_or(tr("PkgMngr is up to date."))?;
    let asset = asset(&release).ok_or(tr("That release has no PkgMngr zip."))?;
    require_checksum(asset)?;
    keep_following(data, &version())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Beside the exe, so that moving it into place stays on one drive.
    let work = exe.parent().ok_or("unusable folder")?.join(format!(".pkgmngr-work-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| trf("The folder of PkgMngr cannot be written ({}). Restart as administrator, then press Run again.", &[&e]))?;
    let file = work.join(&asset.name);
    let done = github::download(asset, &file, stop, &mut out).and_then(|()| {
        let checked = github::verify(asset, &file)?;
        swap(&exe, &unpack(&file, &work)?)?;
        Ok(checked)
    });
    let _ = fs::remove_dir_all(&work);
    let checked = done?;
    set(State::Updated(release.tag.clone()));
    Ok(trf("Updated PkgMngr to {} ({}).\n{}\nRestart PkgMngr to use it.", &[&release.tag, &checked, &exe.display()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join(r"test\github").join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_running_exe_is_replaced_under_its_own_name() {
        let root = fresh("self");
        let (exe, new) = (root.join("My PkgMngr.exe"), root.join("new.exe"));
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        fs::copy(windows.join(r"System32\ping.exe"), &exe).unwrap();
        fs::write(&new, "new").unwrap();
        let mut running = std::process::Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let swapped = swap(&exe, &new);
        let _ = running.kill();
        let _ = running.wait();
        swapped.unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert!(aside(&exe).is_file());
    }

    #[test]
    fn a_failed_swap_leaves_the_old_exe() {
        let root = fresh("selffail");
        let exe = root.join("a.exe");
        fs::write(&exe, "old").unwrap();
        assert!(swap(&exe, &root.join("missing.exe")).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
    }

    #[test]
    fn the_exe_is_taken_out_of_the_releases_folder() {
        let root = fresh("selfzip");
        fs::create_dir_all(root.join(r"in\PkgMngr")).unwrap();
        fs::write(root.join(r"in\PkgMngr\PkgMngr.exe"), "new").unwrap();
        let zip = root.join("release.zip");
        let status = crate::tools::system32("tar.exe").unwrap().args(["-a", "-cf"]).arg(&zip).arg("-C").arg(root.join("in")).arg("PkgMngr").status().unwrap();
        assert!(status.success());
        fs::create_dir_all(root.join("out")).unwrap();
        assert_eq!(fs::read_to_string(unpack(&zip, &root.join("out")).unwrap()).unwrap(), "new");
        fs::write(&zip, "not a zip").unwrap();
        fs::create_dir_all(root.join("bad")).unwrap();
        assert!(unpack(&zip, &root.join("bad")).is_err());
    }

    #[test]
    fn it_is_listed_once_as_installed() {
        let mut list = vec![Package { version: "0.0.0".into(), ..installed() }];
        put_first(&mut list);
        put_first(&mut list);
        assert_eq!(list, [installed()]);
    }

    #[test]
    fn a_stale_row_for_itself_is_dropped() {
        assert!(!still_wanted(&row("v0.0.0".into())));
        assert!(still_wanted(&row("v999.0.0".into())));
    }

    #[test]
    fn a_release_without_a_checksum_is_not_installed() {
        let asset = |sha256: Option<&str>| Asset { name: "PkgMngr.zip".into(), url: String::new(), size: 1, sha256: sha256.map(String::from) };
        assert!(require_checksum(&asset(None)).is_err());
        assert!(require_checksum(&asset(Some("ab"))).is_ok());
    }

    #[test]
    fn a_test_build_goes_on_taking_pre_releases_after_a_stable_update() {
        let data = fresh("follow");
        keep_following(&data, "1.0.0").unwrap();
        assert!(github::prereleases(&data).is_empty(), "a stable copy stays on stable");
        keep_following(&data, "1.0.1-dev-3").unwrap();
        keep_following(&data, "1.0.1-dev-3").unwrap();
        assert_eq!(github::prereleases(&data), [REPO]);
    }

    #[test]
    fn it_does_not_remove_itself() {
        assert!(run(Path::new("."), Action::Uninstall, &AtomicBool::new(false), |_| {}).is_err());
    }
}
