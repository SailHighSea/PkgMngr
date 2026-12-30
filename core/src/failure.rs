//! Says in plain words why an installer failed, from winget's exit code, what it printed
//! and the installer's own log, and whether PkgMngr can help.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fix {
    /// Run again telling the installer to install for all users.
    Everyone,
    /// Run again as administrator.
    Admin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Advice {
    pub text: &'static str,
    pub fix: Option<Fix>,
}

/// winget's own codes for "package in use", "file in use" and "in use by another
/// application".
const IN_USE: [u32; 3] = [0x8A15_0101, 0x8A15_0103, 0x8A15_0111];

/// The exit code winget reports for the installer it ran.
fn installer_code(screen: &str) -> Option<i64> {
    let rest = screen.rsplit_once("exit code:")?.1.trim_start();
    rest.split(|c: char| !c.is_ascii_digit() && c != '-').next()?.parse().ok()
}

/// The log winget says the installer wrote. A long path may be wrapped over lines.
pub fn log_path(screen: &str) -> Option<String> {
    let rest = screen.rsplit_once("Installer log is available at:")?.1;
    let joined: String = rest.lines().map(str::trim).collect();
    let end = joined.to_ascii_lowercase().find(".log")? + 4;
    Some(joined[..end].to_string())
}

/// `None` when there is nothing more useful to say than the error itself.
pub fn explain(code: i32, screen: &str, log: &str) -> Option<Advice> {
    let advice = |text, fix| Some(Advice { text, fix });
    if log.contains("already installed for everyone") {
        return advice("This app is installed for all users, and the installer only updates it that way.", Some(Fix::Everyone));
    }
    if IN_USE.contains(&(code as u32)) || screen.contains("0x80073d02") || screen.contains("0x80073D02") {
        return advice("The app is open. Close it, then press Run again.", None);
    }
    match installer_code(screen) {
        Some(5 | 740 | 1925 | 1730) => advice("The installer needs administrator rights.", Some(Fix::Admin)),
        Some(1602 | 1223) => advice("The installer was cancelled.", None),
        Some(1618) => advice("Another installation is running. Wait for it to finish, then press Run again.", None),
        Some(1638) => advice("Another version is already installed. Uninstall it first, then install this one.", None),
        Some(1641 | 3010) => advice("Restart Windows to finish.", None),
        Some(1603) if log.contains("MsiSystemRebootPending = 1") => {
            advice("The installer gave up, and Windows is waiting for a restart. Restart, then press Run again.", None)
        }
        Some(1603) => advice("The installer gave up without saying why. Close the app, then try again as administrator.", Some(Fix::Admin)),
        _ => None,
    }
}
