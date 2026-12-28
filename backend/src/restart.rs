//! Closes an app as its close button would, waits, applies a waiting Store update and
//! opens it again. No window is forced shut; what has only gone to the tray is ended, and
//! so are a closed Store app's leftover helpers.

use pkgmngr_core::i18n::{tr, trf};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::Duration,
};

use pkgmngr_core::restart::{app_id, belongs, package_name, register_script, Target};

use crate::tools::{explorer, system32};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM},
    System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        Threading::{OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE},
    },
    UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GW_OWNER, WM_CLOSE},
};

/// Which process started each one.
fn parents() -> HashMap<u32, u32> {
    let mut found = HashMap::new();
    // SAFETY: as in `running`.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            found.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    found
}

/// Every running program's file, by process id. Ones that may not be asked are left out.
fn running() -> HashMap<u32, String> {
    let mut found = HashMap::new();
    // SAFETY: the structure is sized as the API asks, buffers are passed with their
    // lengths, and every handle opened is closed.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
            if !process.is_null() {
                let mut path = [0u16; 1024];
                let mut length = path.len() as u32;
                if QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) != 0 {
                    found.insert(entry.th32ProcessID, String::from_utf16_lossy(&path[..length as usize]));
                }
                CloseHandle(process);
            }
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    found
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> i32 {
    if IsWindowVisible(window) != 0 {
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        (*(list as *mut Vec<(HWND, u32)>)).push((window, process));
    }
    1
}

/// The visible windows of these processes.
fn windows_of(mine: &HashMap<u32, (String, Target)>) -> Vec<(HWND, u32)> {
    let mut windows: Vec<(HWND, u32)> = Vec::new();
    // SAFETY: the list outlives the call, which runs the callback only while it lasts.
    unsafe { EnumWindows(Some(collect), &mut windows as *mut _ as LPARAM) };
    windows.retain(|(_, process)| mine.contains_key(process));
    windows
}

fn end(process: u32) {
    // SAFETY: a process that has gone meanwhile gives no handle; an opened one is closed.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, process);
        if !handle.is_null() {
            TerminateProcess(handle, 0);
            CloseHandle(handle);
        }
    }
}

/// Put before a script: PowerShell adds the user's module folder to the path it was given,
/// and elevated it must not load a module from there.
const OWN_MODULES: &str = r#"$env:PSModulePath = "$PSHOME\Modules"; "#;

/// The version now registered, or `None` when the id is no Store package.
fn register(id: &str) -> Result<Option<String>, String> {
    let Some(name) = package_name(id) else { return Ok(None) };
    let out = system32(r"WindowsPowerShell\v1.0\powershell.exe")?
        .args(["-NoProfile", "-NonInteractive", "-Command", &format!("{OWN_MODULES}{}", register_script(name))])
        .output()
        .map_err(|e| e.to_string())?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_string())),
        Some(2) => Ok(None),
        _ => Err(trf("Windows could not apply the update: {}", &[&String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or(&tr("no reason given"))])),
    }
}

/// The running programs that are the package's, by process id.
fn belonging(id: &str, folders: &[PathBuf], all: &HashMap<u32, String>) -> HashMap<u32, (String, Target)> {
    let folders: Vec<String> = folders.iter().map(|f| f.display().to_string()).collect();
    all.iter()
        .filter(|(process, _)| **process != std::process::id())
        .filter_map(|(&process, exe)| belongs(exe, id, &folders).map(|t| (process, (exe.clone(), t))))
        .collect()
}

/// Which of the apps, each an id and its folders, have something running.
pub fn open_now(apps: &[(String, Vec<PathBuf>)]) -> Vec<String> {
    let all = running();
    apps.iter().filter(|(id, folders)| !belonging(id, folders, &all).is_empty()).map(|(id, _)| id.clone()).collect()
}

/// Asks the app to close, as its close button would, and waits. Returns what opens it
/// again, and whether it is a Store app; `None` when nothing of it was running.
///
/// Many apps only hide in the tray when closed. A program that shows no window any more
/// and still runs after a few seconds is ended. One that shows a window, perhaps asking
/// about unsaved work, is left to its user.
pub fn close(id: &str, folders: &[PathBuf], stop: &AtomicBool) -> Result<Option<(String, bool)>, String> {
    let mine = belonging(id, folders, &running());
    if mine.is_empty() {
        return Ok(None);
    }
    // Main windows are the ones owned by no other.
    // SAFETY: a window that has gone meanwhile only gives no owner.
    let main: Vec<(HWND, u32)> = windows_of(&mine).into_iter().filter(|(w, _)| unsafe { GetWindow(*w, GW_OWNER) }.is_null()).collect();
    // The program to open again: the one with a window, else the one the others come from.
    let chosen = main.first().map(|&(_, p)| p).or_else(|| {
        let parents = parents();
        let top = mine.keys().copied().filter(|p| !parents.get(p).is_some_and(|parent| mine.contains_key(parent)));
        top.min()
    });
    let Some((exe, target)) = chosen.and_then(|p| mine.get(&p)).cloned() else {
        return Err(tr("It cannot be told which program to reopen: quit it, then press Run again."));
    };
    // Read before closing: an old version's folder may be removed once nothing uses it.
    let store = matches!(target, Target::Store(_));
    if store && main.is_empty() {
        return Err(tr("It has no window to close: quit it from the tray, then open it."));
    }
    let open = match target {
        Target::Program => exe,
        Target::Store(family) => {
            let manifest = PathBuf::from(&exe).ancestors().skip(1).take(3).find_map(|d| fs::read_to_string(d.join("AppxManifest.xml")).ok());
            let app = manifest.as_deref().and_then(app_id).ok_or(tr("It cannot be reopened from here: close and open it yourself."))?;
            format!(r"shell:AppsFolder\{family}!{app}")
        }
    };
    for (window, _) in &main {
        // SAFETY: a window that has gone meanwhile only makes this fail.
        unsafe { PostMessageW(*window, WM_CLOSE, 0, 0) };
    }
    let closing: Vec<u32> = main.iter().map(|&(_, p)| p).collect();
    let mut unseen = 0;
    for _ in 0..120 {
        sleep(Duration::from_millis(500));
        if stop.load(Ordering::SeqCst) {
            return Err(tr("Stopped while waiting for it to close."));
        }
        let now = belonging(id, folders, &running());
        // A Store app's helpers linger by design; only its windows' processes must go.
        if if store { !now.keys().any(|p| closing.contains(p)) } else { now.is_empty() } {
            return Ok(Some((open, store)));
        }
        unseen = if windows_of(&now).is_empty() { unseen + 1 } else { 0 };
        if !store && unseen >= 10 {
            now.keys().for_each(|&p| end(p));
        }
    }
    Err(tr("It is still open, so it was left as it is."))
}

/// Through Explorer, so the app does not inherit admin rights from PkgMngr.
pub fn reopen(open: &str) -> Result<(), String> {
    explorer()?.arg(open).spawn().map(drop).map_err(|e| e.to_string())
}

/// Says what was done. Blocks while the app asks its user anything.
pub fn restart(id: &str, folders: &[PathBuf]) -> Result<String, String> {
    let Some((open, store)) = close(id, folders, &AtomicBool::new(false))? else {
        // Nothing to close, but Windows may still be holding the new version back.
        return match register(id)? {
            Some(version) => Ok(trf("updated to {}: open it as usual", &[&version])),
            None => Err(tr("It is not running: open it as usual.")),
        };
    };
    // A helper process may outlive the window for a moment, so try more than once.
    let mut applied = Ok(None);
    for _ in 0..if store { 3 } else { 0 } {
        applied = register(id);
        if applied.is_ok() {
            break;
        }
        sleep(Duration::from_secs(2));
    }
    // Opened again even if that failed.
    reopen(&open)?;
    Ok(match applied? {
        Some(version) => trf("restarted, now {}", &[&version]),
        None => "restarted".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;

    /// A program with no window, as one that waits in the tray.
    #[test]
    fn an_app_without_a_window_is_ended_and_named_for_reopening() {
        let dir = std::env::temp_dir().join(format!("pkgmngr-close-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("waits.exe");
        fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut child = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(crate::tools::CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let folders = [dir.clone()];
        assert_eq!(open_now(&[("Sample.Waits".into(), folders.to_vec())]), ["Sample.Waits"]);
        let (open, store) = close("Sample.Waits", &folders, &AtomicBool::new(false)).unwrap().unwrap();
        assert!(open.eq_ignore_ascii_case(&exe.display().to_string()) && !store, "{open}");
        assert!(child.try_wait().unwrap().is_some(), "it has ended");
        let _ = fs::remove_dir_all(dir);
    }
}
