//! Runs winget without administrator rights while PkgMngr has them. A program started
//! that way cannot use a pseudoconsole of ours, so a second copy of PkgMngr is started
//! with Explorer's rights: it runs winget as usual and writes the screen to a file.

use std::{
    fs, io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};

use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_TIMEOUT},
    System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList,
        OpenProcess, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject, CREATE_NO_WINDOW,
        EXTENDED_STARTUPINFO_PRESENT, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION,
        PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, STARTUPINFOEXW,
    },
    UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
};

use crate::{
    runner::{self, check},
    tools,
};

/// The argument that makes this exe the helper.
pub const FLAG: &str = "--relay";

/// Explorer, which runs with the user's normal rights even when this app is elevated.
fn shell() -> io::Result<OwnedHandle> {
    let mut id = 0;
    // SAFETY: the out-pointer is valid, and a successful handle is owned once.
    unsafe {
        GetWindowThreadProcessId(GetShellWindow(), &mut id);
        let process = OpenProcess(PROCESS_CREATE_PROCESS, 0, id);
        check(i32::from(!process.is_null()))?;
        Ok(OwnedHandle::from_raw_handle(process))
    }
}

/// Starts a program with Explorer as its parent, and so with Explorer's rights.
fn spawn(program: &Path, args: &[String]) -> io::Result<OwnedHandle> {
    let shell = shell()?;
    // Read by CreateProcessW through the attribute list, so it outlives the call.
    let parent: HANDLE = shell.as_raw_handle();
    let mut command = runner::command_line(program, args);
    let mut size = 0;
    // SAFETY: the first call only reports the size. The buffer is u64s for alignment,
    // lives until after DeleteProcThreadAttributeList, and every pointer is valid.
    unsafe {
        InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
        let mut buffer = vec![0u64; size.div_ceil(8)];
        let mut startup: STARTUPINFOEXW = std::mem::zeroed();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = buffer.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(startup.lpAttributeList, 1, 0, &mut size))?;
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        let started = check(UpdateProcThreadAttribute(
            startup.lpAttributeList,
            0,
            PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
            (&raw const parent).cast(),
            size_of::<HANDLE>(),
            null_mut(),
            null(),
        ))
        .and_then(|()| {
            check(CreateProcessW(
                null(),
                command.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
                null(),
                null(),
                &startup.StartupInfo,
                &mut info,
            ))
        });
        DeleteProcThreadAttributeList(startup.lpAttributeList);
        started?;
        drop(OwnedHandle::from_raw_handle(info.hThread));
        Ok(OwnedHandle::from_raw_handle(info.hProcess))
    }
}

/// Waits for the process, calling `tick` while it runs and once after. `stop` kills it.
fn wait(process: &OwnedHandle, stop: &AtomicBool, mut tick: impl FnMut()) -> io::Result<i32> {
    // SAFETY: `process` is an open process handle.
    while unsafe { WaitForSingleObject(process.as_raw_handle(), 100) } == WAIT_TIMEOUT {
        if stop.load(Ordering::SeqCst) {
            // SAFETY: as above. Its pseudoconsole closes with it, which ends winget.
            unsafe { TerminateProcess(process.as_raw_handle(), 1) };
        }
        tick();
    }
    tick();
    let mut code = 0;
    // SAFETY: the process has exited and `code` is a valid out-pointer.
    check(unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) })?;
    Ok(code as i32)
}

/// Like `runner::stream` for winget, without administrator rights.
pub fn winget(args: &[String], stop: &AtomicBool, mut out: impl FnMut(String)) -> io::Result<i32> {
    let report = std::env::temp_dir().join(format!("PkgMngr-relay-{}.txt", std::process::id()));
    let _ = fs::remove_file(&report);
    let mut line = vec![FLAG.to_string(), report.to_string_lossy().into_owned()];
    line.extend_from_slice(args);
    let process = spawn(&std::env::current_exe()?, &line)?;
    let mut shown = String::new();
    let code = wait(&process, stop, || {
        if let Ok(text) = fs::read_to_string(&report) {
            if text != shown {
                shown.clone_from(&text);
                out(text);
            }
        }
    });
    let _ = fs::remove_file(&report);
    code
}

/// The helper itself. It only ever uninstalls, which is all it is needed for.
pub fn serve(report: &Path, args: &[String]) -> i32 {
    if args.first().map(String::as_str) != Some("uninstall") {
        return 1;
    }
    let next = report.with_extension("new");
    let write = |text: String| {
        // Renamed into place, so the other side never reads half a screen.
        if fs::write(&next, text).is_ok() {
            let _ = fs::rename(&next, report);
        }
    };
    let Some(winget) = tools::winget_path() else { return 1 };
    runner::stream(&winget, args, &AtomicBool::new(false), write).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a desktop, which a build server may not have.
    #[test]
    fn a_program_started_through_the_shell_gives_its_exit_code() {
        // SAFETY: only asks whether there is a shell at all.
        if unsafe { GetShellWindow() }.is_null() {
            return;
        }
        let args = ["/d", "/c", "exit /b 3"].map(String::from);
        let process = spawn(Path::new(r"C:\Windows\System32\cmd.exe"), &args).unwrap();
        assert_eq!(wait(&process, &AtomicBool::new(false), || {}).unwrap(), 3);
    }

    #[test]
    fn the_helper_only_uninstalls() {
        let report = std::env::temp_dir().join("PkgMngr-relay-test.txt");
        assert_eq!(serve(&report, &["install".into()]), 1);
        assert!(!report.exists());
    }
}
