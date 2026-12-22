//! Runs one process in a hidden pseudoconsole and reports what its screen shows.
//! winget draws progress bars only when it is writing to a console.

use std::{
    fs::File,
    io::{self, Read},
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use pkgmngr_core::screen::{Screen, HEIGHT, WIDTH};
use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_TIMEOUT},
    System::{
        Console::{ClosePseudoConsole, CreatePseudoConsole, COORD, HPCON},
        Pipes::CreatePipe,
        Threading::{
            CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList,
            TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject, EXTENDED_STARTUPINFO_PRESENT,
            PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTF_USESTDHANDLES, STARTUPINFOEXW,
        },
    },
};

/// Quotes one argument the way Windows programs split their command line.
fn quote(arg: &str, line: &mut String) {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        line.push_str(arg);
        return;
    }
    line.push('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        if c == '\\' {
            backslashes += 1;
        } else {
            // Backslashes are literal unless a quote follows them.
            if c == '"' {
                line.extend(std::iter::repeat_n('\\', backslashes + 1));
            }
            backslashes = 0;
        }
        line.push(c);
    }
    line.extend(std::iter::repeat_n('\\', backslashes));
    line.push('"');
}

pub fn command_line(program: &Path, args: &[String]) -> Vec<u16> {
    let mut line = String::new();
    quote(&program.to_string_lossy(), &mut line);
    for arg in args {
        line.push(' ');
        quote(arg, &mut line);
    }
    line.encode_utf16().chain([0]).collect()
}

pub fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write): (HANDLE, HANDLE) = (null_mut(), null_mut());
    // SAFETY: both out-pointers are valid, and on success each handle is owned once.
    unsafe {
        check(CreatePipe(&mut read, &mut write, null(), 0))?;
        Ok((OwnedHandle::from_raw_handle(read), OwnedHandle::from_raw_handle(write)))
    }
}

struct Console(HPCON);

impl Drop for Console {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreatePseudoConsole and is closed only here.
        unsafe { ClosePseudoConsole(self.0) }
    }
}

/// Starts the process attached to the pseudoconsole.
fn spawn(console: HPCON, program: &Path, args: &[String]) -> io::Result<OwnedHandle> {
    let mut command = command_line(program, args);
    let mut size = 0;
    // SAFETY: the first call only reports the size. The buffer is u64s for alignment,
    // lives until after DeleteProcThreadAttributeList, and every pointer is valid.
    unsafe {
        InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
        let mut buffer = vec![0u64; size.div_ceil(8)];
        let mut startup: STARTUPINFOEXW = std::mem::zeroed();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // Null standard handles make the child use the console, not ours.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.lpAttributeList = buffer.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(startup.lpAttributeList, 1, 0, &mut size))?;
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        let started = check(UpdateProcThreadAttribute(
            startup.lpAttributeList,
            0,
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
            console as *const _,
            size_of::<HPCON>(),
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
                EXTENDED_STARTUPINFO_PRESENT,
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

/// Returns the exit code. `out` gets the whole screen each time it changes.
/// Setting `stop` kills the process.
pub fn stream(program: &Path, args: &[String], stop: &AtomicBool, mut out: impl FnMut(String)) -> io::Result<i32> {
    let (input_read, input_write) = pipe()?;
    let (output_read, output_write) = pipe()?;
    let mut handle: HPCON = 0;
    let size = COORD { X: WIDTH as i16, Y: HEIGHT as i16 };
    // SAFETY: the pipe handles are open and `handle` is a valid out-pointer.
    let result = unsafe {
        CreatePseudoConsole(size, input_read.as_raw_handle(), output_write.as_raw_handle(), 0, &mut handle)
    };
    if result < 0 {
        return Err(io::Error::other(format!("no pseudoconsole (error {result:#010x})")));
    }
    let console = Console(handle);
    drop((input_read, output_write)); // the console holds its own copies

    // The output must be drained while the process runs and while the console closes.
    let (send, receive) = mpsc::channel();
    let mut reader = File::from(output_read);
    thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(n @ 1..) = reader.read(&mut chunk) {
            if send.send(chunk[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    let process = spawn(console.0, program, args)?;
    let mut screen = Screen::default();
    let mut shown = String::new();
    let mut last = Instant::now();
    let mut update = |screen: &Screen| {
        let text = screen.text();
        if text != shown {
            shown.clone_from(&text);
            out(text);
        }
    };

    loop {
        // SAFETY: `process` is an open process handle.
        let running = unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } == WAIT_TIMEOUT;
        if !running {
            break;
        }
        if stop.load(Ordering::SeqCst) {
            // SAFETY: as above.
            unsafe { TerminateProcess(process.as_raw_handle(), 1) };
        }
        if let Ok(chunk) = receive.recv_timeout(Duration::from_millis(50)) {
            screen.feed(&chunk);
        }
        if last.elapsed() >= Duration::from_millis(100) {
            update(&screen);
            last = Instant::now();
        }
    }
    let mut code = 0;
    // SAFETY: the process has exited and `code` is a valid out-pointer.
    check(unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) })?;

    // Closing flushes the rest of the output, and on some Windows versions blocks
    // until it is read, so it happens on its own thread.
    let closer = thread::spawn({
        let handle = console.0;
        std::mem::forget(console);
        move || drop(Console(handle))
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while let Ok(chunk) = receive.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        screen.feed(&chunk);
    }
    drop(receive);
    drop(input_write);
    drop(closer);
    update(&screen);
    Ok(code as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str], stop: bool) -> (i32, String) {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let mut seen = String::new();
        let program = Path::new(r"C:\Windows\System32\cmd.exe");
        let code = stream(program, &args, &AtomicBool::new(stop), |text| seen = text).unwrap();
        (code, seen)
    }

    #[test]
    fn reports_screen_and_exit_code() {
        let (code, seen) = run(&["/d", "/c", "echo one& echo two 1>&2& exit /b 3"], false);
        assert_eq!(code, 3);
        assert_eq!(seen, "one\ntwo");
    }

    #[test]
    fn stop_kills_the_process() {
        let started = Instant::now();
        let (code, _) = run(&["/d", "/c", "ping -n 30 127.0.0.1"], true);
        assert_ne!(code, 0);
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn arguments_are_quoted_for_windows() {
        let args = [r"a b\", r#"say "hi""#, "plain"].map(String::from);
        let line = command_line(Path::new("x.exe"), &args);
        let text = String::from_utf16(&line[..line.len() - 1]).unwrap();
        assert_eq!(text, r#"x.exe "a b\\" "say \"hi\"" plain"#);
    }

    /// Read-only look at what real winget draws: `cargo test -p pkgmngr probe -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_winget() {
        let args = ["search", "--query", "vscode", "--disable-interactivity"].map(String::from);
        let code = stream(&crate::tools::winget_path().unwrap(), &args, &AtomicBool::new(false), |text| {
            println!("---- screen ----\n{text}");
        });
        println!("exit {code:?}");
    }
}
