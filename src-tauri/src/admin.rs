//! Whether the app is elevated, starting an elevated copy of it, and what that copy takes
//! from Windows itself instead of from variables and folders the user can change.

use std::{
    ffi::OsString,
    io,
    mem::size_of,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::{
    core::GUID,
    Win32::{
        Security::{GetTokenInformation, TokenElevation, TokenElevationType, TokenElevationTypeFull, TOKEN_ELEVATION, TOKEN_INFORMATION_CLASS, TOKEN_QUERY},
        Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
        System::{
            Com::CoTaskMemFree,
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
            SystemInformation::GetSystemWindowsDirectoryW,
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
        UI::{
            Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath, ShellExecuteW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};

/// One fact about this process's token, written over `value`; false when it cannot be read.
fn token_fact<T>(class: TOKEN_INFORMATION_CLASS, value: &mut T) -> bool {
    // SAFETY: the out-pointers are valid, the size matches the buffer, and the token
    // handle is closed once by OwnedHandle.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let token = OwnedHandle::from_raw_handle(token);
        let mut length = 0;
        GetTokenInformation(token.as_raw_handle(), class, (value as *mut T).cast(), size_of::<T>() as u32, &mut length) != 0
    }
}

pub fn is_elevated() -> bool {
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    token_fact(TokenElevation, &mut elevation) && elevation.TokenIsElevated != 0
}

/// Elevated by a UAC prompt, so the same sign-in also has a token without the rights. With
/// UAC off there is none, and nothing to drop to.
pub fn can_drop_rights() -> bool {
    let mut kind = 0;
    token_fact(TokenElevationType, &mut kind) && kind == TokenElevationTypeFull
}

/// The Windows folder as Windows knows it, whatever `SystemRoot` says.
pub fn windows_dir() -> Option<PathBuf> {
    let mut buffer = [0u16; 260];
    // SAFETY: the buffer is passed with its length.
    let length = unsafe { GetSystemWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    (length > 0 && length < buffer.len()).then(|| OsString::from_wide(&buffer[..length]).into())
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut text = null_mut();
    // SAFETY: on success `text` is NUL-terminated; it is freed once either way.
    unsafe {
        let found = SHGetKnownFolderPath(id, 0, null_mut(), &mut text) >= 0;
        let path = found.then(|| {
            let length = (0..).take_while(|&i| *text.add(i) != 0).count();
            PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(text, length)))
        });
        CoTaskMemFree(text.cast());
        path
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A variable as set for the whole computer, which only an administrator can change.
fn machine_variable(name: &str) -> Option<OsString> {
    let key = wide(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment");
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: the strings are NUL-terminated and the buffer is passed with its size.
    let code =
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), buffer.as_mut_ptr().cast(), &mut bytes) };
    let text = buffer.split(|&c| c == 0).next()?;
    (code == 0 && !text.is_empty()).then(|| OsString::from_wide(text))
}

/// Variables that make WebView2 or .NET load code or open a way in.
fn lets_code_in(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    ["WEBVIEW2_", "COR_", "CORECLR_"].iter().any(|start| name.starts_with(start))
        || ["DOTNET_STARTUP_HOOKS", "DOTNET_ADDITIONAL_DEPS", "DOTNET_SHARED_STORE"].contains(&name.as_str())
}

/// For the elevated copy, before it starts a thread or a window: the variables it inherits
/// can be set by any program of the user's, so they are removed or taken from Windows.
pub fn clean_environment() {
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(lets_code_in) {
            std::env::remove_var(name);
        }
    }
    if let Some(windows) = windows_dir() {
        let system = windows.join("System32");
        std::env::set_var("SystemRoot", &windows);
        std::env::set_var("windir", &windows);
        std::env::set_var("ComSpec", system.join("cmd.exe"));
        let mut modules = system.join(r"WindowsPowerShell\v1.0\Modules").into_os_string();
        if let Some(programs) = known_folder(&FOLDERID_ProgramFiles) {
            std::env::set_var("ProgramFiles", &programs);
            modules.push(";");
            modules.push(programs.join(r"WindowsPowerShell\Modules"));
        }
        std::env::set_var("PSModulePath", modules);
    }
    if let Some(data) = known_folder(&FOLDERID_ProgramData) {
        std::env::set_var("ProgramData", &data);
        std::env::set_var("ALLUSERSPROFILE", &data);
    }
    // Chocolatey also loads its extensions from there, so only the computer's own value counts.
    match machine_variable("ChocolateyInstall") {
        Some(folder) => std::env::set_var("ChocolateyInstall", folder),
        None => std::env::remove_var("ChocolateyInstall"),
    }
}

/// The version inside a package's full name, `Name_1.2.3.4_arch__publisher`.
fn package_version(full: &str) -> Vec<u64> {
    full.split('_').nth(1).unwrap_or_default().split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// `winget.exe` in the newest App Installer package, under `Program Files\WindowsApps` where
/// the user cannot write. The alias in the user's own folders is not to be trusted here.
pub fn winget_package() -> Option<PathBuf> {
    let apps = known_folder(&FOLDERID_ProgramFiles)?.join("WindowsApps");
    let family = wide("Microsoft.DesktopAppInstaller_8wekyb3d8bbwe");
    let (mut count, mut length) = (0, 0);
    // SAFETY: the first call only reports the sizes; the second gets buffers of those sizes,
    // and each name it returns is a NUL-terminated string inside `text`.
    let names: Vec<Vec<u16>> = unsafe {
        GetPackagesByPackageFamily(family.as_ptr(), &mut count, null_mut(), &mut length, null_mut());
        let mut names = vec![null_mut(); count as usize];
        let mut text = vec![0u16; length as usize];
        if count == 0 || GetPackagesByPackageFamily(family.as_ptr(), &mut count, names.as_mut_ptr(), &mut length, text.as_mut_ptr()) != 0 {
            return None;
        }
        names.truncate(count as usize);
        names.into_iter().map(|name| std::slice::from_raw_parts(name, (0..).take_while(|&i| *name.add(i) != 0).count() + 1).to_vec()).collect()
    };
    names
        .into_iter()
        .filter_map(|name| {
            let mut path = [0u16; 1024];
            let mut size = path.len() as u32;
            // SAFETY: the name is NUL-terminated and the buffer is passed with its length.
            let code = unsafe { GetPackagePathByFullName(name.as_ptr(), &mut size, path.as_mut_ptr()) };
            let folder = PathBuf::from(OsString::from_wide(path.split(|&c| c == 0).next()?));
            let program = folder.join("winget.exe");
            (code == 0 && inside(&folder, &apps) && program.is_file()).then(|| (package_version(&String::from_utf16_lossy(&name)), program))
        })
        .max()
        .map(|(_, program)| program)
}

/// Whether `path` is below `folder`; Windows does not mind the case of either.
fn inside(path: &Path, folder: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let path = lower(path);
    path != lower(folder) && path.starts_with(lower(folder))
}

/// Asks Windows to start this exe as administrator. Fails if the prompt is declined.
pub fn start_elevated() -> io::Result<()> {
    let exe: Vec<u16> = std::env::current_exe()?.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
    // So that the new copy does not just show this one and leave.
    let restart: Vec<u16> = "--restart".encode_utf16().chain([0]).collect();
    // SAFETY: the strings are NUL-terminated and outlive the call.
    let result = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), exe.as_ptr(), restart.as_ptr(), null(), SW_SHOWNORMAL) };
    // Values up to 32 are error codes.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_that_load_code_are_known() {
        for name in [
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "webview2_browser_executable_folder",
            "COR_PROFILER_PATH",
            "CoreCLR_Enable_Profiling",
            "DOTNET_STARTUP_HOOKS",
        ] {
            assert!(lets_code_in(name), "{name}");
        }
        for name in ["PATH", "CARGO_HOME", "SCOOP", "DOTNET_ROOT", "COMPUTERNAME"] {
            assert!(!lets_code_in(name), "{name}");
        }
    }

    #[test]
    fn windows_is_asked_for_its_own_folders() {
        assert!(windows_dir().unwrap().join(r"System32\cmd.exe").is_file());
        assert!(known_folder(&FOLDERID_ProgramFiles).unwrap().is_dir());
        assert!(known_folder(&FOLDERID_ProgramData).unwrap().is_dir());
        assert!(machine_variable("ComSpec").is_some());
        assert!(machine_variable("PkgMngrNoSuchVariable").is_none());
    }

    #[test]
    fn a_package_is_ordered_by_its_version_and_must_be_inside_the_folder() {
        assert!(package_version("App_1.25.10.0_x64__abc") > package_version("App_1.9.0.0_x64__abc"));
        assert!(inside(Path::new(r"C:\PROGRAM FILES\WindowsApps\App"), Path::new(r"C:\Program Files\windowsapps")));
        assert!(!inside(Path::new(r"C:\Program Files\WindowsAppsX\App"), Path::new(r"C:\Program Files\WindowsApps")));
        assert!(!inside(Path::new(r"C:\Program Files\WindowsApps"), Path::new(r"C:\Program Files\WindowsApps")));
    }

    /// The package found on this computer: `cargo test -p pkgmngr probe_winget_package -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs winget"]
    fn probe_winget_package() {
        let program = winget_package().expect("no App Installer package");
        let out = std::process::Command::new(&program).arg("--version").output().unwrap();
        println!("{} -> {} {}", program.display(), out.status, String::from_utf8_lossy(&out.stdout).trim());
        assert!(out.status.success());
    }
}
