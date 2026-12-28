//! Runs a tool without administrator rights while PkgMngr has them. A program started
//! that way can use neither a pseudoconsole nor pipes of ours, so a second copy of PkgMngr
//! is started with Explorer's rights: it runs the tool and writes what it said to a file.

use pkgmngr_core::i18n::tr;
use std::{
    fs, io,
    mem::size_of,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::{CommandExt, ExitStatusExt},
    },
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Output},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_TIMEOUT},
    System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList, OpenProcess, UpdateProcThreadAttribute,
        WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED, EXTENDED_STARTUPINFO_PRESENT, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION,
        PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, STARTUPINFOEXW,
    },
    UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
};

use crate::{
    admin,
    runner::{self, check, Running},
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
fn spawn(program: &Path, args: &[String]) -> io::Result<Running> {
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
                EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW | CREATE_SUSPENDED,
                null(),
                null(),
                &startup.StartupInfo,
                &mut info,
            ))
        });
        DeleteProcThreadAttributeList(startup.lpAttributeList);
        started?;
        Ok(Running::resume(&info))
    }
}

/// Waits for the process, calling `tick` while it runs and once after. `stop` kills it.
fn wait(running: &Running, stop: &AtomicBool, mut tick: impl FnMut()) -> io::Result<i32> {
    let process = &running.process;
    // SAFETY: `process` is an open process handle.
    while unsafe { WaitForSingleObject(process.as_raw_handle(), 100) } == WAIT_TIMEOUT {
        if stop.load(Ordering::SeqCst) {
            running.kill();
        }
        tick();
    }
    tick();
    let mut code = 0;
    // SAFETY: the process has exited and `code` is a valid out-pointer.
    check(unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) })?;
    Ok(code as i32)
}

/// A file for one helper to write to; several run at once.
fn report_file() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let report = std::env::temp_dir().join(format!("PkgMngr-relay-{}-{}.txt", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_file(&report);
    report
}

fn helper(report: &Path, mode: &str, program: &Path, args: &[String]) -> io::Result<Running> {
    let mut line = vec![FLAG.to_string(), report.to_string_lossy().into_owned(), mode.into(), program.to_string_lossy().into_owned()];
    line.extend_from_slice(args);
    spawn(&std::env::current_exe()?, &line)
}

/// Like `runner::stream`, without administrator rights.
pub fn stream(program: &Path, args: &[String], stop: &AtomicBool, mut out: impl FnMut(String)) -> io::Result<i32> {
    let report = report_file();
    let process = helper(&report, "screen", program, args)?;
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

/// Like `Command::output`, without administrator rights.
pub fn output(program: &Path, args: &[String]) -> io::Result<Output> {
    let report = report_file();
    let process = helper(&report, "capture", program, args)?;
    let code = wait(&process, &AtomicBool::new(false), || {});
    let written = fs::read(&report);
    let _ = fs::remove_file(&report);
    code?;
    written.ok().and_then(|bytes| unpack(&bytes)).ok_or_else(|| io::Error::other(tr("it could not be run without administrator rights")))
}

/// The exit code, the length of the output, the output, then the errors.
fn pack(output: &Output) -> Vec<u8> {
    let code = output.status.code().unwrap_or(-1);
    let mut bytes = code.to_le_bytes().to_vec();
    bytes.extend((output.stdout.len() as u64).to_le_bytes());
    bytes.extend(&output.stdout);
    bytes.extend(&output.stderr);
    bytes
}

fn unpack(bytes: &[u8]) -> Option<Output> {
    let (code, rest) = bytes.split_first_chunk::<4>()?;
    let (length, rest) = rest.split_first_chunk::<8>()?;
    let (stdout, stderr) = rest.split_at_checked(usize::try_from(u64::from_le_bytes(*length)).ok()?)?;
    Some(Output { status: ExitStatus::from_raw(u32::from_le_bytes(*code)), stdout: stdout.to_vec(), stderr: stderr.to_vec() })
}

/// The helper itself: `report mode program args…`. It runs what it is told with the rights
/// it has, so it refuses to run with rights that could have been dropped.
pub fn serve(report: &Path, args: &[String]) -> i32 {
    let [mode, program, args @ ..] = args else { return 1 };
    if admin::can_drop_rights() {
        return 1;
    }
    let next = report.with_extension("new");
    let write = |bytes: &[u8]| {
        // Renamed into place, so the other side never reads half of it.
        fs::write(&next, bytes).and_then(|()| fs::rename(&next, report)).is_ok()
    };
    match mode.as_str() {
        "screen" => runner::stream(Path::new(program), args, &AtomicBool::new(false), |text| {
            write(text.as_bytes());
        })
        .unwrap_or(1),
        "capture" => match Command::new(program).args(args).creation_flags(CREATE_NO_WINDOW).output() {
            Ok(output) => i32::from(!write(&pack(&output))),
            Err(_) => 1,
        },
        _ => 1,
    }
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
    fn the_helper_reports_what_the_tool_said() {
        let report = report_file();
        let args = ["capture", r"C:\Windows\System32\cmd.exe", "/d", "/c", "echo one& echo two 1>&2& exit /b 3"].map(String::from);
        assert_eq!(serve(&report, &args), 0);
        let output = unpack(&fs::read(&report).unwrap()).unwrap();
        let _ = fs::remove_file(&report);
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "one");
        assert_eq!(String::from_utf8_lossy(&output.stderr).trim(), "two");
    }

    #[test]
    fn a_damaged_or_unknown_request_does_nothing() {
        let report = report_file();
        assert_eq!(serve(&report, &[]), 1);
        assert_eq!(serve(&report, &["other".into(), "cmd.exe".into()]), 1);
        assert!(!report.exists());
        for damaged in [&b""[..], b"abc", &[0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255]] {
            assert!(unpack(damaged).is_none());
        }
    }
}
