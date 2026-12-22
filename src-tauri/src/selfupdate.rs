//! Updating PkgMngr itself, wherever it is run from. Windows lets a running exe be renamed,
//! so the new one is put under the old name and used from the next start.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Mutex},
    thread,
    time::Duration,
};

use pkgmngr_core::{
    github::{all, Release},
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
fn latest(data: &Path) -> Result<Option<Release>, String> {
    let pre = version().contains('-') || github::prereleases(data).iter().any(|id| is_self(id));
    if !pre {
        return github::fetch(data, REPO);
    }
    Ok(github::ask(REPO, "?per_page=30")?.and_then(|body| highest(all(REPO, &body))))
}

fn row(tag: String) -> Package {
    Package { name: "PkgMngr".into(), id: REPO.into(), version: version(), available: Some(tag), source: "github".into() }
}

/// Asks GitHub; the row for the Updates list when there is a newer release. A failure is
/// kept for the About page, so that it does not spoil the other sources' list.
pub fn check(data: &Path) -> Option<Package> {
    if matches!(state(), State::Updated(_)) {
        return None;
    }
    let found = latest(data);
    set(match found {
        Ok(Some(release)) if newer(&version(), &release.tag) => State::Available(release.tag),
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
    !is_self(&package.id)
        || !matches!(state(), State::Updated(_)) && package.available.as_deref().is_some_and(|tag| newer(&version(), tag))
}

#[derive(Serialize)]
pub struct Status {
    /// "unchecked", "current", "available", "updated" or "failed".
    state: &'static str,
    /// The newer version, or why the check failed.
    detail: String,
    /// The running exe.
    path: String,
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
    fs::rename(exe, &old).map_err(|e| format!("The old exe could not be moved: {e}"))?;
    fs::rename(new, exe).map_err(|e| {
        let _ = fs::rename(&old, exe);
        format!("The new exe could not be put in place: {e}")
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

/// Downloads the newest release, checks it and puts it where the running exe is.
pub fn run(data: &Path, action: Action, stop: &AtomicBool, mut out: impl FnMut(String)) -> Result<String, String> {
    if action == Action::Uninstall {
        return Err("PkgMngr cannot remove itself. Close it, then delete the exe and PkgMngrData.".into());
    }
    if let State::Updated(tag) = state() {
        return Ok(format!("{tag} is already in place. Restart PkgMngr to use it."));
    }
    let release = latest(data)?.filter(|r| newer(&version(), &r.tag)).ok_or("PkgMngr is up to date.")?;
    let asset = asset(&release).ok_or("That release has no PkgMngr exe.")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Beside the exe, so that moving it into place stays on one drive.
    let work = exe.parent().ok_or("unusable folder")?.join(format!(".pkgmngr-work-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("The folder of PkgMngr cannot be written ({e}). Restart as administrator, then press Run again."))?;
    let file = work.join(&asset.name);
    let done = github::download(asset, &file, stop, &mut out).and_then(|()| {
        let checked = github::verify(asset, &file)?;
        swap(&exe, &file)?;
        Ok(checked)
    });
    let _ = fs::remove_dir_all(&work);
    let checked = done?;
    set(State::Updated(release.tag.clone()));
    Ok(format!("Updated PkgMngr to {} ({checked}).\n{}\nRestart PkgMngr to use it.", release.tag, exe.display()))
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
    fn a_stale_row_for_itself_is_dropped() {
        assert!(!still_wanted(&row("v0.0.0".into())));
        assert!(still_wanted(&row("v999.0.0".into())));
    }

    #[test]
    fn it_does_not_remove_itself() {
        assert!(run(Path::new("."), Action::Uninstall, &AtomicBool::new(false), |_| {}).is_err());
    }
}
