//! Closes an app as its close button would, waits, applies a waiting Store update and
//! opens it again. No window is forced shut; only a closed Store app's leftover helpers are.

use std::{collections::HashMap, fs, os::windows::process::CommandExt, path::PathBuf, process::Command, thread::sleep, time::Duration};

use pkgmngr_core::restart::{app_id, belongs, package_name, register_script, Target};

use crate::CREATE_NO_WINDOW;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM},
    System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GW_OWNER, WM_CLOSE},
};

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
    // Main windows only: visible, and owned by no other.
    if IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null() {
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        (*(list as *mut Vec<(HWND, u32)>)).push((window, process));
    }
    1
}

/// The version now registered, or `None` when the id is no Store package.
fn register(id: &str) -> Result<Option<String>, String> {
    let Some(name) = package_name(id) else { return Ok(None) };
    let root = std::env::var_os("SystemRoot").ok_or("no Windows folder")?;
    let out = Command::new(PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &register_script(name)])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_string())),
        Some(2) => Ok(None),
        _ => Err(format!("Windows could not apply the update: {}", String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("no reason given"))),
    }
}

/// Says what was done. Blocks while the app asks its user anything.
pub fn restart(id: &str, folders: &[PathBuf]) -> Result<String, String> {
    let folders: Vec<String> = folders.iter().map(|f| f.display().to_string()).collect();
    let mine: HashMap<u32, (String, Target)> = running()
        .into_iter()
        .filter(|(process, _)| *process != std::process::id())
        .filter_map(|(process, exe)| belongs(&exe, id, &folders).map(|t| (process, (exe, t))))
        .collect();
    if mine.is_empty() {
        // Nothing to close, but Windows may still be holding the new version back.
        return match register(id)? {
            Some(version) => Ok(format!("updated to {version}: open it as usual")),
            None => Err("It is not running: open it as usual.".into()),
        };
    }
    let mut windows: Vec<(HWND, u32)> = Vec::new();
    // SAFETY: the list outlives the call, which runs the callback only while it lasts.
    unsafe { EnumWindows(Some(collect), &mut windows as *mut _ as LPARAM) };
    windows.retain(|(_, process)| mine.contains_key(process));
    let Some((exe, target)) = windows.first().and_then(|(_, p)| mine.get(p)).cloned() else {
        return Err("It has no window to close: quit it from the tray, then open it.".into());
    };
    // Read before closing: an old version's folder may be removed once nothing uses it.
    let store = matches!(target, Target::Store(_));
    let open = match target {
        Target::Program => exe.clone(),
        Target::Store(family) => {
            let manifest = PathBuf::from(&exe).ancestors().skip(1).take(3).find_map(|d| fs::read_to_string(d.join("AppxManifest.xml")).ok());
            let app = manifest.as_deref().and_then(app_id).ok_or("It cannot be reopened from here: close and open it yourself.")?;
            format!(r"shell:AppsFolder\{family}!{app}")
        }
    };
    for (window, _) in &windows {
        // SAFETY: a window that has gone meanwhile only makes this fail.
        unsafe { PostMessageW(*window, WM_CLOSE, 0, 0) };
    }
    let closing: Vec<u32> = windows.iter().map(|&(_, p)| p).collect();
    for _ in 0..120 {
        sleep(Duration::from_millis(500));
        if !running().keys().any(|p| closing.contains(p)) {
            // A helper process may outlive the window for a moment, so try more than once.
            let mut applied = Ok(None);
            for _ in 0..if store { 3 } else { 0 } {
                applied = register(id);
                if applied.is_ok() {
                    break;
                }
                sleep(Duration::from_secs(2));
            }
            // Opened again even if that failed. Through Explorer, so it does not inherit
            // admin rights from PkgMngr.
            let windows = std::env::var_os("SystemRoot").ok_or("no Windows folder")?;
            Command::new(PathBuf::from(windows).join("explorer.exe")).arg(open).spawn().map_err(|e| e.to_string())?;
            return Ok(match applied? {
                Some(version) => format!("restarted, now {version}"),
                None => "restarted".into(),
            });
        }
    }
    Err("It is still open, so it was left as it is.".into())
}
